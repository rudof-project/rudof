use crate::errors::InputSpecError;
use crate::formats::UrlSpec;
#[cfg(target_family = "wasm")]
use crate::utils::{Client, Response};
use either::Either;
use regex::Regex;
#[cfg(not(target_family = "wasm"))]
use reqwest::blocking::{Client, Response};
use reqwest::header::{ACCEPT, HeaderValue, USER_AGENT};
use rudof_iri::IriS;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::sync::LazyLock;
use std::{
    fmt::Display,
    fs,
    io::{self, BufReader, StdinLock},
    path::{Path, PathBuf},
    str::FromStr,
};
#[cfg(not(target_family = "wasm"))]
use url::Url;

/// Specification for different input sources in Rudof.
///
/// Represents the various ways data can be provided to Rudof:
/// from files, standard input, URLs, or raw strings.
#[derive(Debug, Clone)]
pub enum InputSpec {
    /// Input from a file path on the filesystem
    Path(PathBuf),
    /// Input from standard input (stdin)
    Stdin,
    /// Input from a raw string in memory
    Str(String),
    /// Input from a URL (HTTP/HTTPS)
    Url(UrlSpec),
}

/// Reader type that can handle input from multiple sources.
///
/// This type implements [`io::BufRead`] and uses Either types to represent
/// the different possible reader implementations (stdin, file, HTTP response, or string).
pub type InputSpecReader =
    Either<StdinLock<'static>, Either<BufReader<fs::File>, Either<BufReader<Response>, BufReader<Cursor<Vec<u8>>>>>>;

// ============================================================================
// InputSpec
// ============================================================================

impl InputSpec {
    /// Creates an InputSpec from a file path.
    pub fn path<P: AsRef<Path>>(path: P) -> InputSpec {
        InputSpec::Path(PathBuf::from(path.as_ref()))
    }

    /// Returns a human-readable name for the input source.
    pub fn source_name(&self) -> String {
        match self {
            InputSpec::Path(path_buf) => path_buf.display().to_string(),
            InputSpec::Stdin => "stdin".to_owned(),
            InputSpec::Url(url_spec) => url_spec.to_string(),
            InputSpec::Str(_) => "string".to_owned(),
        }
    }

    pub fn str(s: &str) -> InputSpec {
        InputSpec::Str(s.to_owned())
    }

    /// Identifies the document, so that two reads of it have the same blank nodes. The standard input is
    /// a new document each time.
    pub(crate) fn document_id(&self) -> Option<String> {
        match self {
            InputSpec::Path(path) => {
                let path = path.canonicalize().unwrap_or_else(|_| path.clone());
                Some(format!("path:{}", path.display()))
            },
            InputSpec::Stdin => None,
            InputSpec::Str(text) => {
                let mut hasher = DefaultHasher::new();
                text.hash(&mut hasher);
                Some(format!("text:{}:{:x}", text.len(), hasher.finish()))
            },
            InputSpec::Url(url) => Some(format!("url:{}", url.url())),
        }
    }

    /// Converts the InputSpec to an IRI (Internationalized Resource Identifier).
    ///
    /// File paths are converted to file:// URLs, and other sources get appropriate IRI representations.
    pub fn as_iri(&self) -> Result<IriS, InputSpecError> {
        match self {
            #[cfg(not(target_family = "wasm"))]
            InputSpec::Path(path) => {
                let path_absolute = path.canonicalize().map_err(|err| InputSpecError::AbsolutePathError {
                    path: path.to_string_lossy().to_string(),
                    error: err,
                })?;
                let url = Url::from_file_path(path_absolute)
                    .map_err(|()| InputSpecError::FromFilePath { path: path.clone() })?;
                Ok(IriS::new_unchecked(url.as_str()))
            },
            #[cfg(target_family = "wasm")]
            InputSpec::Path(_) => Err(InputSpecError::WasmNotSupported {
                operation: "File path operations".to_string(),
            }),
            InputSpec::Stdin => Ok(IriS::new_unchecked("file://stdin")),
            InputSpec::Str(_s) => Ok(IriS::new_unchecked("file://str")),
            InputSpec::Url(url) => Ok(IriS::new_unchecked(url.to_string().as_str())),
        }
    }

    /// Opens the input source for reading.
    ///
    /// # Parameters
    /// - `accept`: Optional HTTP Accept header value for URL requests
    /// - `context_error`: Context string for error messages
    ///
    /// # Returns
    /// A reader that implements `BufRead` for the input source.
    ///
    /// # Note
    /// The initial version of this code was inspired by [patharg](https://github.com/jwodder/patharg/blob/edd912e865143646fd7bb4c7796aa919fa5622b3/src/lib.rs#L264)
    pub fn open_read(&self, accept: Option<&str>, context_error: &str) -> Result<InputSpecReader, InputSpecError> {
        match self {
            InputSpec::Stdin => Ok(Either::Left(io::stdin().lock())),
            InputSpec::Path(p) => match fs::File::open(p) {
                Ok(reader) => Ok(Either::Right(Either::Left(BufReader::new(reader)))),
                Err(e) => Err(InputSpecError::OpenPathError {
                    msg: context_error.to_owned(),
                    path: p.to_path_buf(),
                    err: e,
                }),
            },
            InputSpec::Url(url_spec) => {
                let url = url_spec.url().clone();
                let resp = match accept {
                    None => url_spec.client().get(url_spec.url().as_str()),
                    Some(accept_str) => {
                        let mut headers = reqwest::header::HeaderMap::new();
                        let accept_value =
                            HeaderValue::from_str(accept_str).map_err(|e| InputSpecError::AcceptValue {
                                context: context_error.to_owned(),
                                str: accept_str.to_owned(),
                                error: e.to_string(),
                            })?;
                        headers.insert(ACCEPT, accept_value);
                        let user_agent_rudof = HeaderValue::from_str("rudof")
                            .map_err(|e| InputSpecError::UserAgentValue { error: e.to_string() })?;
                        headers.insert(USER_AGENT, user_agent_rudof);
                        let client = Client::builder()
                            .default_headers(headers)
                            .build()
                            .map_err(|e| InputSpecError::ClientBuilderError { error: format!("{e}") })?;
                        client.get(url_spec.url().as_str())
                    },
                }
                .send()
                .map_err(|e| InputSpecError::UrlDerefError {
                    url,
                    error: format!("{e}"),
                })?;
                let reader = BufReader::new(resp);
                Ok(Either::Right(Either::Right(Either::Left(reader))))
            },
            InputSpec::Str(s) => {
                // The following code had the problem that it didn't detect properly if the file didn't exist
                let cursor = Cursor::new(s.clone().into_bytes());
                let reader = BufReader::new(cursor);
                /*let path = Path::new(s);
                let file = File::open(&path).map_err(|e| InputSpecError::OpenPathError {
                    msg: context_error.to_string(),
                    path: path.to_path_buf(),
                    err: e,
                })?; */
                // let reader = BufReader::new(file);
                // Ok(Either::Right(Either::Left(reader)))
                Ok(Either::Right(Either::Right(Either::Right(reader))))
            },
        }
    }

    /// Attempts to guess a base IRI for the input source.
    ///
    /// Used when no explicit base IRI is provided for relative IRI resolution.
    pub fn guess_base(&self) -> Result<String, InputSpecError> {
        match self {
            #[cfg(not(target_family = "wasm"))]
            InputSpec::Path(path) => {
                let absolute_path = fs::canonicalize(path).map_err(|err| InputSpecError::AbsolutePathError {
                    path: path.to_string_lossy().to_string(),
                    error: err,
                })?;
                let url: Url = Url::from_file_path(absolute_path).map_err(|()| InputSpecError::GuessBaseFromPath {
                    path: path.to_path_buf(),
                })?;
                Ok(url.to_string())
            },
            #[cfg(target_family = "wasm")]
            InputSpec::Path(_) => Err(InputSpecError::WasmNotSupported {
                operation: "File path operations".to_string(),
            }),
            InputSpec::Stdin => Ok("stdin://".to_owned()),
            InputSpec::Url(url_spec) => Ok(url_spec.url().to_string()),
            InputSpec::Str(_) => Ok("string://".to_owned()),
        }
    }
}

impl Display for InputSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self {
            InputSpec::Path(path_buf) => write!(f, "Path: {}", path_buf.display()),
            InputSpec::Stdin => write!(f, "Stdin"),
            InputSpec::Url(url_spec) => write!(f, "Url: {url_spec}"),
            InputSpec::Str(s) => write!(f, "String: {s}"),
        }
    }
}

impl FromStr for InputSpec {
    type Err = InputSpecError;

    /// Parses a string into an InputSpec.
    ///
    /// # Logic
    /// - "-" becomes Stdin
    /// - Strings starting with "http://" or "https://" become URLs
    /// - Existing file paths become Path
    /// - Everything else becomes a raw string (Str)
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // TODO - This probably needs some improvements
        // `~` must also be allowed beyond the first character: Windows 8.3
        // short names (e.g. `C:\Users\RUNNER~1\AppData\Local\Temp\...`, as
        // used by GitHub Actions' Windows runners for temp directories) put
        // it in the middle of a path component, not just at the start.
        #[allow(clippy::unwrap_in_result)] // Valid regex
        static FILEPATH_REGEX: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^[.~/a-zA-Z0-9]?[/\\a-zA-Z0-9._:~-]*$").unwrap());
        // A CURIE-like token (`alias:local`, e.g. `es:E10`) matches the loose
        // filepath regex above (it allows ':') but is never a legitimate
        // filesystem path — unlike a Windows drive-letter path, its "local"
        // part contains no path separator. Let it fall through to `Str`
        // instead of demanding it exist as a file, so callers that know
        // about prefixes (e.g. the CLI's `--schema`/`--shapemap`, which can
        // expand it against an endpoint's prefix map) get a chance to
        // resolve it before it's treated as a literal string.
        #[allow(clippy::unwrap_in_result)] // Valid regex
        static CURIE_LIKE_REGEX: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^[A-Za-z][A-Za-z0-9._-]*:[^/\\]+$").unwrap());

        if s.is_empty() {
            return Err(InputSpecError::InvalidInput {
                error: "The provided input is empty".to_owned(),
            });
        }

        match s {
            _ if s == "-" => Ok(InputSpec::Stdin),
            _ if s.starts_with("http://") => {
                let url_spec = UrlSpec::parse(s)?;
                Ok(InputSpec::Url(url_spec))
            },
            _ if s.starts_with("https://") => {
                let url_spec = UrlSpec::parse(s)?;
                Ok(InputSpec::Url(url_spec))
            },
            _ if CURIE_LIKE_REGEX.is_match(s) && !Path::new(s).exists() => Ok(InputSpec::Str(s.to_owned())),
            _ if FILEPATH_REGEX.is_match(s) => {
                let path = Path::new(s);
                if !path.exists() {
                    return Err(InputSpecError::FileDoesntExist { str: s.to_owned() });
                }
                if path.is_dir() {
                    return Err(InputSpecError::PathIsDir { str: s.to_owned() });
                }

                let pb: PathBuf = PathBuf::from_str(s).map_err(|e| InputSpecError::ParsingPathError {
                    str: s.to_owned(),
                    error: format!("{e}"),
                })?;
                Ok(InputSpec::Path(pb))
            },
            _ if Path::new(s).is_file() || Path::new(s).is_dir() => {
                let path = Path::new(s);
                if path.is_dir() {
                    return Err(InputSpecError::PathIsDir { str: s.to_owned() });
                }
                Ok(InputSpec::Path(PathBuf::from(s)))
            },
            _ => Ok(InputSpec::Str(s.to_owned())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_with_tilde_component_is_recognized_as_path() {
        // Regression test: Windows 8.3 short names (e.g. the temp dirs
        // GitHub Actions' Windows runners use) put a `~` in the middle of a
        // path component, like `RUNNER~1`. That must still resolve to
        // `InputSpec::Path`, not fall through to `InputSpec::Str`.
        let dir = std::env::temp_dir().join("input_spec_test_RUNNER~1");
        fs::create_dir_all(&dir).unwrap();
        let file_path = dir.join("cache.bin");
        fs::write(&file_path, b"content").unwrap();

        let s = file_path.to_str().unwrap();
        let spec = InputSpec::from_str(s).unwrap();
        assert!(matches!(spec, InputSpec::Path(_)), "expected Path, got {spec:?}");

        fs::remove_dir_all(&dir).unwrap();
    }
}

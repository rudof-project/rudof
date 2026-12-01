//! `rudof_microdata`: prints the RDF of the microdata in an HTML file as N-Triples.

use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

use rudof_microdata::{MicrodataParser, Registry};

const USAGE: &str = "Usage: rudof_microdata <file.html> [--base <IRI>] [--registry <registry.json>]";

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        },
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut input = None;
    let mut base = None;
    let mut registry = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--base" => base = Some(args.next().ok_or(USAGE)?),
            "--registry" => registry = Some(args.next().ok_or(USAGE)?),
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            },
            _ if input.is_none() && !arg.starts_with('-') => input = Some(arg),
            _ => return Err(USAGE.to_string()),
        }
    }
    let input = input.ok_or(USAGE)?;
    let html = fs::read_to_string(&input).map_err(|e| format!("Cannot read {input}: {e}"))?;
    let base = match base {
        Some(base) => base,
        None => file_url(Path::new(&input))?,
    };
    let registry = match registry {
        Some(path) => {
            let json = fs::read_to_string(&path).map_err(|e| format!("Cannot read {path}: {e}"))?;
            Registry::from_json(&json).map_err(|e| e.to_string())?
        },
        None => Registry::default(),
    };
    let triples = MicrodataParser::new(&base)
        .map_err(|e| e.to_string())?
        .with_registry(registry)
        .parse(&html)
        .map_err(|e| e.to_string())?;
    for triple in triples {
        println!("{triple} .");
    }
    Ok(())
}

/// The `file:` URL of a local file, used as the default base.
fn file_url(path: &Path) -> Result<String, String> {
    let absolute = path
        .canonicalize()
        .map_err(|e| format!("Cannot resolve {}: {e}", path.display()))?;
    let path = absolute.to_string_lossy().replace('\\', "/").replace(' ', "%20");
    Ok(if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    })
}

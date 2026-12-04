use anyhow::{Context, Result};
use rudof_iri::IriS;
use serde::Deserialize;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
pub struct Manifest {
    pub schema_root: PathBuf,
    pub case: Vec<CaseSpec>,
}

#[derive(Debug, Deserialize)]
pub struct CaseSpec {
    pub id: String,
    pub schema: PathBuf,
    pub data: PathBuf,
    pub shapemap: PathBuf,
    #[serde(default)]
    pub size: Size,
}

#[derive(Debug, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    #[default]
    Small,
    Large,
}

impl Size {
    pub fn tag(self) -> &'static str {
        match self {
            Size::Small => "small",
            Size::Large => "large",
        }
    }
}

/// Fully-materialized inputs for a single test case.
pub struct Case {
    pub id: String,
    /// Names the schema of the case: its folder if it has one, else its file stem. Cases that
    /// share a schema share this name.
    pub schema_id: String,
    pub size: Size,
    pub schema_path: PathBuf,
    pub data_path: PathBuf,
    pub shapemap_path: PathBuf,
    pub schema_src: String,
    pub data_src: String,
    pub shapemap_src: String,
    pub base: IriS,
    pub source_iri: IriS,
}

pub fn load_corpus(manifest_path: &Path) -> anyhow::Result<Vec<Case>> {
    let manifest_text =
        std::fs::read_to_string(manifest_path).with_context(|| format!("read mainfest {}", manifest_path.display()))?;
    let manifest: Manifest =
        toml::from_str(&manifest_text).with_context(|| format!("parse manifest {}", manifest_path.display()))?;

    let manifest_dir = manifest_path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("manifest has no parent dir: {}", manifest_path.display()))?
        .canonicalize()
        .with_context(|| format!("canonicalize {}", manifest_path.display()))?;
    let root = manifest_dir.join(&manifest.schema_root);

    manifest.case.into_iter().map(|spec| load_case(spec, &root)).collect()
}

fn load_case(spec: CaseSpec, root: &Path) -> anyhow::Result<Case> {
    let schema_path = root
        .join(&spec.schema)
        .canonicalize()
        .with_context(|| format!("canonicalize schema {}", spec.schema.display()))?;
    let data_path = root
        .join(&spec.data)
        .canonicalize()
        .with_context(|| format!("canonicalize data {}", spec.data.display()))?;
    let shapemap_path = root
        .join(&spec.shapemap)
        .canonicalize()
        .with_context(|| format!("canonicalize shapemap {}", spec.shapemap.display()))?;

    let schema_src =
        std::fs::read_to_string(&schema_path).with_context(|| format!("read schema {}", schema_path.display()))?;
    let data_src = std::fs::read_to_string(&data_path).with_context(|| format!("read data {}", data_path.display()))?;
    let shapemap_src = std::fs::read_to_string(&shapemap_path)
        .with_context(|| format!("read shapemap {}", shapemap_path.display()))?;

    let schema_dir = schema_path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("schema has no parent dir: {}", schema_path.display()))?;
    let base_str = format!("{}/", file_iri(schema_dir));
    let base = IriS::new(&base_str).with_context(|| format!("create base IRI from {}", base_str))?;

    let source_iri_str = file_iri(&schema_path);
    let source_iri =
        IriS::new(&source_iri_str).with_context(|| format!("create source IRI from {}", source_iri_str))?;

    let schema_id = match spec.schema.parent().and_then(|p| p.file_name()) {
        Some(dir) => dir.to_string_lossy().into_owned(),
        None => spec
            .schema
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
    };

    Ok(Case {
        id: spec.id,
        schema_id,
        size: spec.size,
        schema_path,
        data_path,
        shapemap_path,
        schema_src,
        data_src,
        shapemap_src,
        base,
        source_iri,
    })
}

/// The `file:` IRI of an absolute path. On Windows, `canonicalize` returns `\\?\C:\...`, which
/// is not a valid IRI as it is.
fn file_iri(path: &Path) -> String {
    let s = path.display().to_string();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s).replace('\\', "/");
    if s.starts_with('/') {
        format!("file://{s}")
    } else {
        format!("file:///{s}")
    }
}

/// One case for each distinct schema, for the stages that do not read the data.
pub fn distinct_schemas(cases: &[Case]) -> Vec<&Case> {
    let mut seen = std::collections::HashSet::new();
    cases.iter().filter(|c| seen.insert(&c.schema_path)).collect()
}

/// Loads the cases of one corpus, extracting its zip first if needed.
pub fn load(size: Size) -> Result<Vec<Case>> {
    let zip_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join(format!("{}.zip", size.tag()));
    let dir = ensure_extracted(&zip_path, &work_dir().join("corpus").join(size.tag()))?;
    load_corpus(&dir.join("manifest.toml"))
}

pub fn load_all() -> Result<Vec<Case>> {
    let mut cases = load(Size::Small)?;
    cases.extend(load(Size::Large)?);
    Ok(cases)
}

/// The directory under `target/` where the benchmarks write extracted corpora and caches.
pub fn work_dir() -> PathBuf {
    match std::env::var("CARGO_TARGET_DIR") {
        Ok(dir) => PathBuf::from(dir).join("bench-shex"),
        Err(_) => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/bench-shex"),
    }
}

const STAMP: &str = ".zip-hash";

/// Extracts `zip_path` into `target`, unless `target` already holds that same zip. Returns
/// `target`. The hash stamp makes a changed zip replace an old extraction.
fn ensure_extracted(zip_path: &Path, target: &Path) -> Result<PathBuf> {
    let bytes = std::fs::read(zip_path).with_context(|| format!("read {}", zip_path.display()))?;
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let stamp = format!("{:016x}", hasher.finish());

    let stamp_path = target.join(STAMP);
    if std::fs::read_to_string(&stamp_path).is_ok_and(|s| s == stamp) {
        return Ok(target.to_path_buf());
    }
    if target.exists() {
        std::fs::remove_dir_all(target).with_context(|| format!("remove {}", target.display()))?;
    }
    std::fs::create_dir_all(target).with_context(|| format!("create {}", target.display()))?;
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).with_context(|| format!("read zip {}", zip_path.display()))?;
    archive
        .extract(target)
        .with_context(|| format!("extract into {}", target.display()))?;
    std::fs::write(&stamp_path, stamp).with_context(|| format!("write {}", stamp_path.display()))?;
    Ok(target.to_path_buf())
}

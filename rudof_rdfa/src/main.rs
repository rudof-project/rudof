//! `rudof_rdfa`: prints the RDF of the RDFa in an HTML file as N-Triples.

use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

use rudof_iri::IriS;
use rudof_rdf::rdf_core::{BuildRDF, RDFFormat};
use rudof_rdfa::RdfaParser;

const USAGE: &str = "Usage: rudof_rdfa <file.html> [--base <IRI>]";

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
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--base" => base = Some(args.next().ok_or(USAGE)?),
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
    // Without --base, relative IRIs resolve against the file: URL of the input.
    let base = match base {
        Some(base) => IriS::new(&base).map_err(|e| format!("Invalid base IRI {base}: {e}"))?,
        None => IriS::try_from(Path::new(&input)).map_err(|e| e.to_string())?,
    };
    let graph = RdfaParser::with_base(base).parse(&html).map_err(|e| e.to_string())?;
    graph
        .serialize(&RDFFormat::NTriples, &mut io::stdout().lock())
        .map_err(|e| e.to_string())
}

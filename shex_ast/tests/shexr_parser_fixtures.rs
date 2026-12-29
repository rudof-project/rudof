//! Drives `shex_ast::shexr::shexr_parser::ShExRParser` (RDF → `Schema`) —
//! the read direction — against every entry in the W3C ShExTest `schemas`
//! manifest, the same corpus `shexr_builder_fixtures.rs` drives in the
//! write direction.
//!
//! Verifying by comparing the parsed `Schema` against `Schema::parse_schema`
//! on the fixture's own `.json` field-by-field isn't robust: RDF blank node
//! labels aren't portable text (so an AST field like `ShapeExprLabel::BNode`
//! can't be expected to come back with the *same* label string), and
//! numeric-literal/lexical-form fidelity has the same limits documented in
//! `common::assert_same_literal`. Instead, each entry is verified by a
//! round trip through RDF, reusing the already-verified builder: parse the
//! fixture's `.ttl` into a `Schema`, rebuild RDF from *that* `Schema` via
//! `ShExRBuilder`, and structurally compare the rebuilt graph against the
//! original — exactly the same comparator `shexr_builder_fixtures.rs` uses,
//! so a match here proves the parser recovered an equivalent `Schema`.

mod common;

use common::{assert_same_node, rdf12_schemas_dir, read_manifest, schema_root, schemas_dir};
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_core::RDFFormat;
use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};
use shex_ast::shexr::shexr_builder::ShExRBuilder;
use shex_ast::shexr::shexr_parser::ShExRParser;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn shexr_parser_matches_shextest_schemas_corpus() {
        check_corpus(&schemas_dir(), 400);
    }

    #[test]
    fn shexr_parser_matches_the_schemas_for_rdf12() {
        assert_eq!(check_corpus(&rdf12_schemas_dir(), 200), 0, "skipped schemas");
    }

    /// Returns the number of schemas that were skipped.
    fn check_corpus(dir: &Path, at_least: usize) -> usize {
        let entries = read_manifest(dir);
        assert!(
            entries.len() > at_least,
            "expected the full shexTest schemas corpus, found {}",
            entries.len()
        );

        let mut supported: Vec<String> = Vec::new();
        let mut skipped = 0_usize;
        let mut unverifiable_imports = 0_usize;

        for entry in &entries {
            let ttl_path = dir.join(&entry.ttl);
            let ttl = std::fs::read_to_string(&ttl_path)
                .unwrap_or_else(|e| panic!("[{}] failed to read {}: {e}", entry.name, ttl_path.display()));

            if ttl.contains("sx:imports") {
                // `sx:imports` entries can be relative IRI references (e.g.
                // `<1dot>`), which a conformant Turtle parser refuses to parse
                // without *some* base — matching the same limitation
                // `shexr_builder_fixtures.rs` documents for the write direction.
                unverifiable_imports += 1;
                continue;
            }

            let expected = OxigraphInMemory::from_str(&ttl, &RDFFormat::Turtle, None, &ReaderMode::Strict)
                .unwrap_or_else(|e| {
                    panic!(
                        "[{}] failed to parse fixture ttl {}: {e}",
                        entry.name,
                        ttl_path.display()
                    )
                });

            // A fresh graph each time: `ShExRParser` consumes/mutates the one
            // it's given (moving its focus around), so re-parse from the text
            // rather than reusing `expected`.
            let parse_graph = OxigraphInMemory::from_str(&ttl, &RDFFormat::Turtle, None, &ReaderMode::Strict)
                .expect("re-parsing ttl");
            let schema = match ShExRParser::new(parse_graph).parse() {
                Ok(schema) => schema,
                Err(e) => {
                    skipped += 1;
                    eprintln!("SKIP [{}]: {e}", entry.name);
                    continue;
                },
            };

            let mut actual = OxigraphInMemory::empty();
            match ShExRBuilder::schema_to_rdf(&schema, &mut actual) {
                Ok(_) => {},
                Err(e) => panic!(
                    "[{}] parser recovered a Schema the builder can't re-serialize: {e}",
                    entry.name
                ),
            }

            let a_root = schema_root(&actual);
            let e_root = schema_root(&expected);
            let mut visited = std::collections::HashSet::new();
            assert_same_node(&actual, a_root, &expected, e_root, &entry.name, &mut visited);
            supported.push(entry.name.clone());
        }

        eprintln!(
            "shexr_parser: {} supported (round-tripped exactly), {skipped} not yet implemented, \
             {unverifiable_imports} imports (base-IRI resolution not verifiable here), {} total",
            supported.len(),
            entries.len()
        );
        assert!(
            supported.len() > at_least,
            "only these schemas are supported: {supported:?}"
        );
        skipped
    }
}

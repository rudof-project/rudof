# rudof_rdfa

[![crates.io](https://img.shields.io/crates/v/rudof_rdfa.svg)](https://crates.io/crates/rudof_rdfa)
[![docs.rs](https://img.shields.io/docsrs/rudof_rdfa)](https://docs.rs/rudof_rdfa)

Extracts RDF from the [RDFa](https://www.w3.org/TR/rdfa-primer/) in HTML documents. It follows [RDFa Core 1.1](https://www.w3.org/TR/rdfa-core/) and [HTML+RDFa 1.1](https://www.w3.org/TR/rdfa-in-html/).

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add rudof_rdfa
```

## Usage

Parse an HTML document. Relative IRIs resolve against the base IRI. A `<base>` element in the document replaces it. `parse` returns a new in-memory graph of [`rudof_rdf`](https://crates.io/crates/rudof_rdf).

```rust
use rudof_rdfa::RdfaParser;

let html = r#"<div vocab="http://schema.org/" typeof="Person">
  <span property="name">Alice</span>
</div>"#;
let graph = RdfaParser::new("http://example.org/")?.parse(html)?;
assert_eq!(graph.len(), 3);
# Ok::<(), rudof_rdfa::RdfaError>(())
```

`parse_into` adds the triples to a graph that you give. The graph can be of any type that implements the `BuildRDF` trait of `rudof_rdf`:

```rust
use rudof_rdfa::RdfaParser;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_impl::OxigraphInMemory;

let mut graph = OxigraphInMemory::empty();
let html = r#"<p about="http://example.org/a" property="http://example.org/name">A</p>"#;
RdfaParser::new("http://example.org/")?.parse_into(html, &mut graph)?;
assert_eq!(graph.len(), 1);
# Ok::<(), rudof_rdfa::RdfaError>(())
```

The crate also has a command line tool. It prints the triples as N-Triples:

```sh
rudof_rdfa person.html --base http://example.org/people
```

For this `person.html`:

```html
<!DOCTYPE html>
<html lang="en">
<body vocab="http://schema.org/">
  <div resource="#alice" typeof="Person">
    <span property="name">Alice</span>
    <a property="url" href="https://alice.example.org/">Home page</a>
    <span property="knows" typeof="Person"><span property="name">Bob</span></span>
  </div>
</body>
</html>
```

The output is as follows. The order of the triples can change.

```text
<http://example.org/people> <http://www.w3.org/ns/rdfa#usesVocabulary> <http://schema.org/> .
<http://example.org/people#alice> <http://schema.org/knows> _:b0 .
<http://example.org/people#alice> <http://schema.org/url> <https://alice.example.org/> .
<http://example.org/people#alice> <http://schema.org/name> "Alice"@en .
<http://example.org/people#alice> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://schema.org/Person> .
_:b0 <http://schema.org/name> "Bob"@en .
_:b0 <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://schema.org/Person> .
```

The first triple comes from `@vocab`. RDFa Core 1.1 requires it. Without `--base`, the base is the `file:` URL of the input.

## Internals

- The HTML parser is [`scraper`](https://crates.io/crates/scraper), which uses `html5ever`. It parses documents as browsers do.
- The crate uses only rudof types for RDF: `IriS` of [`rudof_iri`](https://crates.io/crates/rudof_iri) for IRIs, and the terms, literals, vocabularies and `BuildRDF` trait of `rudof_rdf`.
- `processor.rs` implements the processing sequence of RDFa Core 1.1, section 7.5. Its comments refer to the steps of that section.
- `initial_context.rs` has the prefixes and terms that every document can use without a declaration.
- These HTML+RDFa 1.1 rules apply:
  - The `<base>` element sets the base IRI.
  - The `lang` attribute sets the language of literals, and `xmlns:` attributes declare prefixes.
  - If an element has `@property`, the terms in its `@rel` and `@rev` are ignored.
  - The `head` and `body` elements without `@about` use the parent object as their subject.
  - The value of `@datetime`, or the text of a `time` element, gets an XSD date or time datatype from its lexical form.
  - Property copying with `rdfa:copy` and `rdfa:Pattern`. This step changes the output of the document, so the processor collects the triples first. Then it writes them to the graph.
- The processor graph, which reports warnings and errors as RDF, is not implemented.
- Vocabulary expansion, which reads the vocabularies of `@vocab` from the web, is not implemented.

## Tests

The RDFa test suite is the `tests/rdfa-website` git submodule. Fetch it and run the tests:

```sh
git submodule update --init --recursive
cargo test -p rudof_rdfa
```

`tests/rdfa_suite.rs` runs the 171 tests for RDFa 1.1 in HTML5. The tests of the suite are templates. The runner builds the HTML5 document of each test as the suite site does. Then it checks the result with the SPARQL ASK query of the test.

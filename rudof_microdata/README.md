# rudof_microdata

[![crates.io](https://img.shields.io/crates/v/rudof_microdata.svg)](https://crates.io/crates/rudof_microdata)
[![docs.rs](https://img.shields.io/docsrs/rudof_microdata)](https://docs.rs/rudof_microdata)

Extracts RDF from the [microdata](https://html.spec.whatwg.org/multipage/microdata.html) in HTML documents. It follows the W3C [Microdata to RDF](https://w3c.github.io/microdata-rdf/) specification.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add rudof_microdata
```

## Usage

Parse an HTML document. Relative URLs resolve against the base IRI.

```rust
use rudof_microdata::MicrodataParser;

let html = r#"<div itemscope itemtype="http://schema.org/Person">
  <span itemprop="name">Alice</span>
</div>"#;
let triples = MicrodataParser::new("http://example.org/")?.parse(html)?;
for triple in triples {
    println!("{triple} .");
}
# Ok::<(), rudof_microdata::MicrodataError>(())
```

The parser uses the default vocabulary registry of <http://www.w3.org/ns/md>. Use `with_registry` and `Registry::from_json` to use another registry.

The crate also has a command line tool. It prints the triples as N-Triples:

```sh
rudof_microdata person.html --base http://example.org/people
```

For this `person.html`:

```html
<div itemscope itemtype="http://schema.org/Person" itemid="#alice">
  <span itemprop="name">Alice</span>
  <a itemprop="url" href="https://alice.example.org/">Home page</a>
  <link itemprop="additionalType" href="http://xmlns.com/foaf/0.1/Person">
</div>
```

The output is:

```text
<http://example.org/people#alice> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://schema.org/Person> .
<http://example.org/people#alice> <http://schema.org/name> "Alice" .
<http://example.org/people#alice> <http://schema.org/url> <https://alice.example.org/> .
<http://example.org/people#alice> <http://schema.org/additionalType> <http://xmlns.com/foaf/0.1/Person> .
<http://example.org/people#alice> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://xmlns.com/foaf/0.1/Person> .
```

The last triple comes from vocabulary expansion. The registry says that `schema:additionalType` is a sub-property of `rdf:type`. Without `--base`, the base is the `file:` URL of the input. `--registry <file.json>` replaces the default registry.

## Internals

- The HTML parser is [`scraper`](https://crates.io/crates/scraper), which uses `html5ever`. It parses documents as browsers do.
- `extractor.rs` implements the algorithm of the specification. It indexes the elements in tree order, finds the properties of each item with the HTML "properties of an item" algorithm, and generates the triples.
- It supports the experimental `itemprop-reverse` attribute.
- An item that is its own property value, for example through `itemref`, is an error.
- Token properties of items without a type resolve against the document base, for example `<doc.html#name>`. The test suite expects this.

## Tests

The W3C test suite is the `tests/microdata-rdf` git submodule. Fetch it and run the tests:

```sh
git submodule update --init --recursive
cargo test -p rudof_microdata
```

`tests/microdata_rdf_suite.rs` runs each entry of the manifest as one test. The `ERRATA` list in that file fixes known errors in the expected results of the suite.

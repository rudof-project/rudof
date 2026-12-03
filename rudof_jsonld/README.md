# rudof_jsonld

[![crates.io](https://img.shields.io/crates/v/rudof_jsonld.svg)](https://crates.io/crates/rudof_jsonld)
[![docs.rs](https://img.shields.io/docsrs/rudof_jsonld)](https://docs.rs/rudof_jsonld)

Extracts RDF from the JSON-LD `<script>` elements of HTML documents. It follows the [HTML content algorithms](https://www.w3.org/TR/json-ld11-api/#html-content-algorithms) of JSON-LD 1.1.

This crate is part of [rudof](https://github.com/rudof-project/rudof).

## Installation

```sh
cargo add rudof_jsonld
```

## Usage

Parse an HTML document. A JSON-LD script element is a `<script>` element with the type `application/ld+json`. Relative IRIs resolve against the base IRI. A `<base>` element in the document replaces it. `parse` returns a new in-memory graph of [`rudof_rdf`](https://crates.io/crates/rudof_rdf).

```rust
use rudof_jsonld::JsonLdHtmlParser;

let html = r#"<script type="application/ld+json">
  {"@context": {"@vocab": "http://schema.org/"}, "@type": "Person", "name": "Alice"}
</script>"#;
let graph = JsonLdHtmlParser::new("http://example.org/")?.parse(html)?;
assert_eq!(graph.len(), 2);
# Ok::<(), rudof_jsonld::JsonLdError>(())
```

By default, the parser reads all the JSON-LD script elements, as the `toRdf` algorithm of JSON-LD 1.1 does. These options change this:

- `with_extract_all_scripts(false)` reads only the first JSON-LD script element.
- `with_fragment(id)` reads only the script element with this `id`. A fragment in the URL of a document does the same.

`extract` returns the JSON of the script elements and the base IRI, without the conversion to RDF. `parse_into` adds the triples to a graph that you give. The graph can be of any type that implements the `BuildRDF` trait of `rudof_rdf`:

```rust
use rudof_jsonld::JsonLdHtmlParser;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_impl::OxigraphInMemory;

let mut graph = OxigraphInMemory::empty();
let html = r#"<script type="application/ld+json">
  {"@id": "http://example.org/a", "http://example.org/name": "A"}
</script>"#;
JsonLdHtmlParser::new("http://example.org/")?.parse_into(html, &mut graph)?;
assert_eq!(graph.len(), 1);
# Ok::<(), rudof_jsonld::JsonLdError>(())
```

The errors `loading document failed` and `invalid script element` of JSON-LD 1.1 have a code. `JsonLdError::code` returns it.

The crate also has a command line tool. It prints the triples as N-Triples:

```sh
rudof_jsonld person.html --base http://example.org/people
```

For this `person.html`:

```html
<!DOCTYPE html>
<html>
<head>
  <script id="alice" type="application/ld+json">
  {
    "@context": {"@vocab": "http://schema.org/"},
    "@id": "#alice",
    "@type": "Person",
    "name": "Alice",
    "knows": {"@type": "Person", "name": "Bob"}
  }
  </script>
  <script id="carol" type="application/ld+json">
  {"@context": {"@vocab": "http://schema.org/"}, "@id": "#carol", "name": "Carol"}
  </script>
</head>
</html>
```

The output is as follows. The order of the triples can change.

```text
<http://example.org/people#alice> <http://schema.org/name> "Alice" .
<http://example.org/people#alice> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://schema.org/Person> .
<http://example.org/people#alice> <http://schema.org/knows> _:b0 .
<http://example.org/people#carol> <http://schema.org/name> "Carol" .
_:b0 <http://schema.org/name> "Bob" .
_:b0 <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://schema.org/Person> .
```

`--script-id carol` reads only the script element with the id `carol`. `--first-script` reads only the first JSON-LD script element. Without `--base`, the base is the `file:` URL of the input.

## Internals

- The HTML parser is [`scraper`](https://crates.io/crates/scraper), which uses `html5ever`. It parses documents as browsers do. The content of a `<script>` element is raw text, so character references such as `&lt;` stay as they are.
- `html.rs` implements the "Process HTML" and "Extract Script Content" algorithms of JSON-LD 1.1.
- The JSON-LD reader of `rudof_rdf` converts the extracted JSON-LD to RDF. It does not load remote contexts.
- `parse_into` gives each blank node of the JSON-LD a new blank node of the graph. Thus the blank nodes of different documents do not clash.
- rudof reads RDF graphs, so the triples of named graphs go into the default graph.
- The `profile` option of JSON-LD 1.1 is not implemented.

## Tests

The JSON-LD test suite is the `tests/json-ld-api` git submodule. Fetch it and run the tests:

```sh
git submodule update --init --recursive
cargo test -p rudof_jsonld
```

`tests/html_suite.rs` runs the 50 tests of `html-manifest.jsonld`. rudof works with RDF, so the runner compares RDF graphs. The expansion, compaction and flattening of a document keep its RDF. Thus the RDF of the extracted JSON-LD must be isomorphic to the RDF of the expected output. For the negative tests, the runner checks the error code.

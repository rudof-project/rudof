# rudof service

`rudof service` shows the service description of a SPARQL endpoint. A service description uses the [SPARQL 1.1 Service Description](https://www.w3.org/TR/sparql11-service-description/) vocabulary, a W3C recommendation, to describe the features that the endpoint supports.

## Example

Show the service description of UniProt:

```sh
$ rudof service -s https://sparql.uniprot.org/sparql -r internal
Service
  endpoint: https://sparql.uniprot.org/sparql
  supportedLanguage: [SPARQL11Query]
  feature: [UnionDefaultGraph, BasicFederatedQuery]
  result_format: [JSON, CSV, TSV, N-TRIPLES, Turtle, RDF/XML, XML]
  default_dataset: Dataset: base://#_1
```

The service description can also be in a file. For example, this is `service.ttl`:

```turtle
prefix sd: <http://www.w3.org/ns/sparql-service-description#>

<http://example.org/sparql> a sd:Service ;
  sd:endpoint <http://example.org/sparql> ;
  sd:supportedLanguage sd:SPARQL11Query ;
  sd:feature sd:BasicFederatedQuery .
```

```sh
$ rudof service -s service.ttl -r internal
Service
 endpoint: http://example.org/sparql
  supportedLanguage: [SPARQL11Query]
  feature: [BasicFederatedQuery]
  result_format: []
  default_dataset: None
  availableGraphs:
```

The default result format is `json`. With `-r mie`, the result is a [MIE](https://crates.io/crates/mie) document that describes the endpoint.

With no `--service`, the command shows the service description that is already loaded. This is useful in [`rudof shell`](./shell.md).

## Configuration file

`--config-file` (`-c`) passes a TOML [configuration file](../general/configuration.md). The `base_iri` key sets the base IRI to resolve relative IRIs in the service description.

## Options

```text
$ rudof service --help
Show information about SPARQL service

Usage: rudof service [OPTIONS]

Options:
  -s, --service <URL>           SPARQL service URL. If omitted, shows the currently loaded service description
  -f, --format <FORMAT>         SPARQL service format [default: turtle] [possible values: turtle, ntriples, rdfxml, trig, n3, nquads, jsonld, pg, html]
  -r, --result-format <FORMAT>  Output result service format [default: json] [possible values: internal, mie, json]
      --reader-mode <MODE>      RDF Reader mode [default: strict] [possible values: lax, strict]
      --base <IRI>              Base used to resolve relative IRIs in the service description
  -c, --config-file <FILE>      Config file name
  -o, --output-file <FILE>      Output file name, default = terminal
      --force-overwrite         Force overwrite to output file if it already exists
  -h, --help                    Print help
```

## See also

- [`rudof query`](./query.md#query-sparql-endpoints): query a SPARQL endpoint.
- [RDF backends](../guides/backends.md): validate and show the data of an endpoint.

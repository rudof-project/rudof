# rudof rdf-config

`rudof rdf-config` reads a model description in the [rdf-config](https://github.com/dbcls/rdf-config) YAML format and shows it. rdf-config, from DBCLS, describes the structure of an RDF dataset: its classes, properties and example values.

For example, this is `model.yaml`. A person has a name, and works for any number of companies:

```yaml
- Person ex:alice ex:bob:
    - a: ex:Person
    - ex:name:
        - person_name: "Alice"
    - ex:worksFor*:
        - company: Company
- Company ex:acme:
    - a: ex:Company
    - ex:name:
        - company_name: "Acme"
```

`-r yaml` writes the model as YAML:

```sh
$ rudof rdf-config -s model.yaml -r yaml
---
- "Person ex:alice ex:bob":
    - a: "ex:Person"
    - "ex:name":
        - person_name: Alice
    - "ex:worksFor*":
        - company: Company
- "Company ex:acme":
    - a: "ex:Company"
    - "ex:name":
        - company_name: Acme
```

The default result format, `internal`, shows the YAML structure that rudof reads. It is useful to find errors in a model.

The rdf-config repository has [example models](https://github.com/dbcls/rdf-config/tree/master/config).

## Convert a model

The [`convert`](convert.md#rdf-config) command converts models to and from ShEx, SHACL, DCTAP and CoShaMo. It also reads the file `prefix.yaml`, in the same folder as the model:

```yaml
ex: <http://example.org/>
```

```sh
$ rudof convert -m rdf-config -s model.yaml -b http://example.org/ -x shex
prefix ex: <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
ex:Person {
    <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>  [ ex:Person ];
    ex:name xsd:string // <http://www.w3.org/2000/01/rdf-schema#label> "person_name"
    // <http://www.w3.org/2004/02/skos/core#example> "Alice";
    ex:worksFor @ex:Company * // <http://www.w3.org/2000/01/rdf-schema#label> "company"
} // <http://www.w3.org/2004/02/skos/core#example> ex:alice
// <http://www.w3.org/2004/02/skos/core#example> ex:bob
ex:Company {
    <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>  [ ex:Company ];
    ex:name xsd:string // <http://www.w3.org/2000/01/rdf-schema#label> "company_name"
    // <http://www.w3.org/2004/02/skos/core#example> "Acme"
} // <http://www.w3.org/2004/02/skos/core#example> ex:acme
```

## Options

```text
$ rudof rdf-config --help
Show information about rdf config

Usage: rudof rdf-config [OPTIONS] --source-file <INPUT>

Options:
  -s, --source-file <INPUT>     Source file name (URI, file or - for stdin)
  -r, --result-format <FORMAT>  Output result rdf-config format [default: internal] [possible values: internal, yaml]
  -f, --format <FORMAT>         rdf-config format [default: yaml] [possible values: yaml]
  -c, --config-file <FILE>      Config file name
  -o, --output-file <FILE>      Output file name, default = terminal
      --force-overwrite         Force overwrite to output file if it already exists
  -h, --help                    Print help
```

## See also

- [`rudof convert`](convert.md#rdf-config) converts rdf-config models from and to other languages.

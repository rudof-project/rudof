# rudof sparql

`rudof sparql` loads a SPARQL query and shows it, without running it. To run the query, use [`query`](./query.md). In the same way, `shex` and `shacl` show a schema, and the validation commands use it.

```sh
rudof sparql -q user.sparql
```

```sparql
prefix : <http://example.org/>
prefix schema: <http://schema.org/>

select ?person ?name ?status where {
  ?person schema:name ?name ;
          :status ?status .
}
```

With no `-q`, the command shows the query that is already loaded. This is useful in [`rudof shell`](./shell.md), where the session state stays between commands. `sparql` and `query` use the same state: `sparql -q FILE` loads and shows a query, and a later `query` without `-q` runs it.

## Options

```text
$ rudof sparql --help
Show information about a SPARQL query

Usage: rudof sparql [OPTIONS]

Options:
  -q, --query <INPUT>       SPARQL query, FILE, URI or - for stdin. If omitted, shows the currently loaded query
  -c, --config-file <FILE>  Config file name
  -o, --output-file <FILE>  Output file name, default = terminal
      --force-overwrite     Force overwrite to output file if it already exists
  -h, --help                Print help
```

## See also

- [`rudof query`](./query.md): run the loaded (or a freshly given) SPARQL query, over local files or a remote endpoint

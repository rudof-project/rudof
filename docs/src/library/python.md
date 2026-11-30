# Python

The [`pyrudof`](https://pypi.org/project/pyrudof/) package gives rudof to Python programs. It needs Python 3.10 or later, and it has no Python dependencies.

```sh
pip install pyrudof
```

## Example

Validate RDF data with a ShEx schema:

```python
from pyrudof import RDFFormat, Rudof, ShapeMapFormat, ShExFormat

schema = """
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
:Person { :name xsd:string }
"""
data = """
PREFIX : <http://example.org/>
:alice :name "Alice" .
"""

with Rudof() as rudof:
    rudof.read_shex(schema, ShExFormat.ShExC)
    rudof.read_data(data, RDFFormat.Turtle)
    rudof.read_shapemap(":alice@:Person", ShapeMapFormat.Compact)
    report = rudof.validate_shex()
    print(f"conforms: {report.conforms}")
    for entry in report:
        print(f"{entry.node} @ {entry.shape}: {entry.status}")
```

The `Rudof` class keeps a session, like the [interactive shell](../cli_usage/shell.md): the data, schemas and results stay loaded between calls.

## Documentation

- The [pyrudof documentation](https://pyrudof.readthedocs.io) has the API reference, guides and examples for each domain: RDF data, ShEx, SHACL, PG-Schema, SPARQL, DCTAP, conversion, comparison and data generation.
- The [examples folder](https://github.com/rudof-project/rudof/tree/master/bindings/python/examples) has runnable scripts. The test suite runs all of them.
- The [rudof tutorials](https://rudof-project.github.io/tutorials) are Jupyter notebooks that use `pyrudof`.

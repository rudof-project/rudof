"""Convert an rdf-config model to ShEx, and a ShEx schema to rdf-config."""

from pyrudof import (
    ConversionFormat,
    ConversionMode,
    ResultConversionFormat,
    ResultConversionMode,
    Rudof,
)

# The second YAML document has the prefixes of the file prefix.yaml
MODEL = """
- Person ex:alice:
  - a: ex:Person
  - ex:name+:
    - name: Alice
  - ex:birthDate?:
    - birth_date: 2000-01-31
  - ex:worksFor*:
    - employer: Company
- Company ex:acme:
  - a: ex:Company
---
ex: <http://example.org/>
"""

SCHEMA = """
PREFIX ex: <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
ex:Book { ex:title xsd:string ; ex:pages xsd:integer ? }
"""


def main() -> None:
    with Rudof() as rudof:
        shex = rudof.convert_schemas(
            MODEL,
            ConversionMode.RdfConfig,
            ResultConversionMode.ShEx,
            ConversionFormat.Yaml,
            ResultConversionFormat.ShExC,
            base="http://example.org/",
        )
        print(shex)
        assert "ex:worksFor" in shex

        model = rudof.convert_schemas(
            SCHEMA,
            ConversionMode.ShEx,
            ResultConversionMode.RdfConfig,
            ConversionFormat.ShExC,
            ResultConversionFormat.Yaml,
        )
        print(model)
        assert model.startswith("- Book:")


if __name__ == "__main__":
    main()

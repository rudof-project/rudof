"""Convert the targets of SHACL shapes to a ShEx ShapeMap, and a ShapeMap to targets."""

from pyrudof import (
    ConversionFormat,
    ConversionMode,
    RDFFormat,
    ResultConversionFormat,
    ResultConversionMode,
    Rudof,
)

SHAPES = """
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:Person a sh:NodeShape ;
  sh:targetSubjectsOf :age ;
  sh:property [ sh:path :name ; sh:minCount 1 ; sh:maxCount 1 ] .
"""

DATA = """
PREFIX : <http://example.org/>
:alice :name "Alice" ; :age 23 .
:bob :age 34 .
"""


def main() -> None:
    with Rudof() as rudof:
        schema = rudof.convert_schemas(
            SHAPES,
            ConversionMode.Shacl,
            ResultConversionMode.ShEx,
            ConversionFormat.Turtle,
            ResultConversionFormat.ShExC,
        )
        print(schema)
        shapemap = rudof.convert_schemas(
            SHAPES,
            ConversionMode.Shacl,
            ResultConversionMode.ShapeMap,
            ConversionFormat.Turtle,
            ResultConversionFormat.Default,
        )
        print(shapemap)

        # The schema and the ShapeMap stay loaded
        rudof.read_data(DATA, RDFFormat.Turtle)
        for violation in rudof.validate_shex().violations:
            print("Not valid:", violation.node)

        shapes = rudof.convert_schemas(
            schema,
            ConversionMode.ShEx,
            ResultConversionMode.Shacl,
            ConversionFormat.ShExC,
            ResultConversionFormat.Turtle,
            shapemap=shapemap,
        )
        print("The shapes have a target:", "sh:targetSubjectsOf :age" in shapes)


if __name__ == "__main__":
    main()

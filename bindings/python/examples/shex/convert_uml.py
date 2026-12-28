"""Convert a ShEx schema to a UML diagram, and the diagram to ShEx."""

from pyrudof import (
    ConversionFormat,
    ConversionMode,
    ResultConversionFormat,
    ResultConversionMode,
    Rudof,
)

SCHEMA = """
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

start = @:Employee
:Person { :name xsd:string }
:Employee @:Person AND { :salary xsd:decimal }
"""


def main() -> None:
    with Rudof() as rudof:
        diagram = rudof.convert_schemas(
            SCHEMA,
            ConversionMode.ShEx,
            ResultConversionMode.Uml,
            ConversionFormat.ShExC,
            ResultConversionFormat.PlantUML,
        )
        print(diagram)

        # You can change the diagram before this step
        schema = rudof.convert_schemas(
            diagram,
            ConversionMode.Uml,
            ResultConversionMode.ShEx,
            ConversionFormat.PlantUML,
            ResultConversionFormat.ShExC,
        )
        print(schema)


if __name__ == "__main__":
    main()

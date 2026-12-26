"""Convert SHACL shapes to CoShaMo, and a CoShaMo model to the other languages."""

from pyrudof import (
    ConversionFormat,
    ConversionMode,
    ResultConversionFormat,
    ResultConversionMode,
    Rudof,
)

SHAPES = """
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person a sh:NodeShape ;
  sh:property [ sh:path :name ; sh:datatype xsd:string ; sh:minCount 1 ; sh:maxCount 1 ] ,
              [ sh:path :knows ; sh:node :Person ] .
"""


def main() -> None:
    with Rudof() as rudof:
        model = rudof.convert_schemas(
            SHAPES,
            ConversionMode.Shacl,
            ResultConversionMode.CoShaMo,
            ConversionFormat.Turtle,
            ResultConversionFormat.Yaml,
        )
        print(model)

        for mode, result_format in [
            (ResultConversionMode.ShEx, ResultConversionFormat.ShExC),
            (ResultConversionMode.Dctap, ResultConversionFormat.Csv),
        ]:
            print(
                rudof.convert_schemas(
                    model,
                    ConversionMode.CoShaMo,
                    mode,
                    ConversionFormat.Yaml,
                    result_format,
                )
            )


if __name__ == "__main__":
    main()

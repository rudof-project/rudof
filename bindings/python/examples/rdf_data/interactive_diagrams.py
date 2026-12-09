"""Draw RDF data and a ShEx schema as interactive HTML pages.

``ResultDataFormat.Html``, ``ShExFormat.Html`` and ``ResultConversionFormat.Html``
write a standalone HTML page. ``VizEngine`` selects the library that draws it:
D3 (the default), Cytoscape or JointJs. In the page, you can drag the boxes
with the mouse. Save the page to a file and open it in a web browser.
"""

from pyrudof import (
    ConversionFormat,
    ConversionMode,
    RDFFormat,
    ResultConversionFormat,
    ResultConversionMode,
    ResultDataFormat,
    Rudof,
    ShExFormat,
    VizEngine,
)

DATA = """
prefix : <http://example.org/>
:alice :knows :bob ; :name "Alice" .
"""

SCHEMA = """
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
:Person { :name xsd:string ; :worksFor @:Company * }
:Company { :name xsd:string }
"""

LIBRARIES = {
    VizEngine.D3: "/d3@",
    VizEngine.Cytoscape: "/cytoscape@",
    VizEngine.JointJs: "/@joint/core@",
}


def main() -> None:
    with Rudof() as rudof:
        rudof.read_data(DATA, RDFFormat.Turtle)
        for engine, library in LIBRARIES.items():
            page = rudof.serialize_data(ResultDataFormat.Html, viz_engine=engine)
            print(f"data with {engine}: html={page.startswith('<!DOCTYPE html>')}, library={library in page}")

        page = rudof.serialize_data(ResultDataFormat.Html)
        print(f"data with the default engine: d3={'/d3@' in page}")

        rudof.read_shex(SCHEMA, ShExFormat.ShExC)
        page = rudof.serialize_current_shex(format=ShExFormat.Html, viz_engine=VizEngine.Cytoscape)
        print(f"schema with Cytoscape: library={'/cytoscape@' in page}")

        page = rudof.convert_schemas(
            SCHEMA,
            ConversionMode.ShEx,
            ResultConversionMode.Uml,
            ConversionFormat.ShExC,
            ResultConversionFormat.Html,
            viz_engine=VizEngine.JointJs,
        )
        print(f"UML with JointJs: library={'/@joint/core@' in page}")


if __name__ == "__main__":
    main()

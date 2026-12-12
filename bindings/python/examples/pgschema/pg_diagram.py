"""Draw property graph data as a diagram.

Each node and each edge is a box. The labels are at the top, and the
properties are below a line, one ``key: values`` line per key.
``ResultDataFormat.PlantUML`` writes PlantUML text, ``ResultDataFormat.Svg``
and ``ResultDataFormat.Png`` draw an image, and ``ResultDataFormat.Html``
writes an interactive HTML page.
"""

from pyrudof import RDFFormat, ResultDataFormat, Rudof, VizEngine

PG_DATA = """
(n1 {Person} [ name: "Tim Berners-Lee", birthDate: 1955 ])
(n2 {City, Metropolis} [ name: "London" ])
(n1) - (r1 {birthPlace}) -> (n2)
"""

NODE_BOX = 'class "n2 : City, Metropolis"'
EDGE_TITLE = "r1 : birthPlace"


def main() -> None:
    with Rudof() as rudof:
        rudof.read_data(PG_DATA, RDFFormat.Pg)
        plantuml = rudof.serialize_data(ResultDataFormat.PlantUML)
        print(f"node box: {NODE_BOX in plantuml}")
        print(f"node fields: {'name: London' in plantuml}")

        page = rudof.serialize_data(ResultDataFormat.Html, viz_engine=VizEngine.Cytoscape)
        print(f"html={page.startswith('<!DOCTYPE html>')}, edge={EDGE_TITLE in page}")


if __name__ == "__main__":
    main()

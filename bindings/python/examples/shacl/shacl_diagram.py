"""Draw a SHACL shapes graph as a class diagram.

Each shape is a box. Its targets are at the top, and each property shape is a
line below, as in ``:name : xsd:string ?``. A ``sh:node`` reference is an arrow
labelled with the path, and ``sh:or`` with shapes is an ``OR`` box.
``ShaclFormat.PlantUML`` writes PlantUML text, ``ShaclFormat.Svg`` and
``ShaclFormat.Png`` draw an image, and ``ShaclFormat.Html`` writes an
interactive HTML page.
"""

from pyrudof import Rudof, ShaclFormat, VizEngine

SHAPES = """
prefix :    <http://example.org/>
prefix sh:  <http://www.w3.org/ns/shacl#>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>

:Person a sh:NodeShape ;
  sh:targetClass :Human ;
  sh:property [ sh:path :name ; sh:datatype xsd:string ; sh:maxCount 1 ] ;
  sh:property [ sh:path :worksFor ; sh:node :Company ] .
:Company a sh:NodeShape .
"""

SHAPE = 'class ":Person"'
PROPERTY = ":name : xsd:string ?"


def main() -> None:
    with Rudof() as rudof:
        rudof.read_shacl(SHAPES, ShaclFormat.Turtle)
        plantuml = rudof.serialize_shacl(ShaclFormat.PlantUML)
        print(f"shape: {SHAPE in plantuml}")
        print(f"property: {PROPERTY in plantuml}")

        page = rudof.serialize_shacl(ShaclFormat.Html, viz_engine=VizEngine.JointJs)
        print(f"html={page.startswith('<!DOCTYPE html>')}, company={':Company' in page}")


if __name__ == "__main__":
    main()

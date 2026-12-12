"""Draw a property graph schema as a class diagram.

Each node type and each edge type is a box. The type name and the labels are at
the top, and each property is a line below, in the PG-Schema syntax. A reference
``@PersonType`` in the labels is an arrow to the box of ``PersonType``.
``PgSchemaFormat.PlantUML`` writes PlantUML text, ``PgSchemaFormat.Svg`` and
``PgSchemaFormat.Png`` draw an image, and ``PgSchemaFormat.Html`` writes an
interactive HTML page.
"""

from pyrudof import PgSchemaFormat, Rudof, VizEngine

SCHEMA = """
CREATE NODE TYPE ( PersonType : Person { name: STRING, OPTIONAL age: INTEGER CHECK > 18 }) ;
CREATE NODE TYPE ( StudentType : @PersonType & Student { id: INTEGER }) ;
CREATE EDGE TYPE (:@PersonType) -[KnowsType : knows { since: INTEGER }]-> (:@PersonType)
"""

NODE_TYPE = 'class "StudentType : Student"'
PROPERTY = "OPTIONAL age: INTEGER CHECK > 18"


def main() -> None:
    with Rudof() as rudof:
        rudof.read_pgschema(SCHEMA, PgSchemaFormat.PgSchemaC)
        plantuml = rudof.serialize_pgschema(PgSchemaFormat.PlantUML)
        print(f"node type: {NODE_TYPE in plantuml}")
        print(f"property: {PROPERTY in plantuml}")

        page = rudof.serialize_pgschema(PgSchemaFormat.Html, viz_engine=VizEngine.JointJs)
        print(f"html={page.startswith('<!DOCTYPE html>')}, edge type={'KnowsType : knows' in page}")


if __name__ == "__main__":
    main()

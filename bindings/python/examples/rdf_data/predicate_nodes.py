"""Draw the predicates of an RDF graph as nodes.

By default, a predicate is the label of an arrow. ``PredicateNodes.Described`` draws
as nodes the predicates that are also the subject or the object of a triple, so the
diagram joins the triples that use a property with the triples that describe it.
``PredicateNodes.All`` draws all the predicates as nodes.

If several triples share a predicate node, the diagram does not show which subject
goes with which object.
"""

from pyrudof import PredicateNodes, RDFFormat, ResultDataFormat, Rudof

DATA = """
prefix : <http://example.org/>
prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#>

:timbl :name "Tim Berners-Lee" ;
       :employer :CERN .
:employer rdfs:range :Company .
"""


def nodes(plantuml: str) -> list[str]:
    """The names of the predicates that are nodes: PlantUML writes them as labels."""
    return sorted(line.split("]]")[0].split()[-1] for line in plantuml.splitlines() if line.startswith("label "))


def main() -> None:
    with Rudof() as rudof:
        rudof.read_data(DATA, RDFFormat.Turtle)
        print(f"default: {nodes(rudof.serialize_data(ResultDataFormat.PlantUML))}")
        for choice in PredicateNodes.all():
            diagram = rudof.serialize_data(ResultDataFormat.PlantUML, predicate_nodes=choice)
            print(f"{choice}: {nodes(diagram)}")

        page = rudof.serialize_data(ResultDataFormat.Html, predicate_nodes=PredicateNodes.Described)
        print(f"interactive page: {page.startswith('<!DOCTYPE html>')}")


if __name__ == "__main__":
    main()

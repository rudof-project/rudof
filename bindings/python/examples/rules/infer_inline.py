"""Infer RDF triples from inline data with SPARQL 1.2 RL rules.

The second rule is recursive: it computes the ancestors of each person.
The result has only the inferred triples, not the data.
"""

from pyrudof import RDFFormat, ResultDataFormat, Rudof

DATA = """
PREFIX : <http://example.org/>
:alice :parent :bob .
:bob :parent :carol .
"""

RULES = """
PREFIX : <http://example.org/>
RULE { ?x :ancestor ?y } WHERE { ?x :parent ?y }
RULE { ?x :ancestor ?z } WHERE { ?x :parent ?y . ?y :ancestor ?z }
"""


def main() -> None:
    with Rudof() as rudof:
        rudof.read_data(DATA, RDFFormat.Turtle)
        rudof.read_rules(RULES)
        print(rudof.infer(ResultDataFormat.NTriples))


if __name__ == "__main__":
    main()

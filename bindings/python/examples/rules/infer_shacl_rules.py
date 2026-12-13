"""Infer RDF triples with the SHACL 1.2 inference rules of a shapes graph.

A SPARQL rule computes the area of each rectangle. A triple rule types the
rectangles with the same width and height as squares. ``rule_sets`` selects
the rules of some rule sets only.
"""

from pyrudof import RDFFormat, ResultDataFormat, Rudof, ShaclFormat

DATA = """
PREFIX : <http://example.org/>
:r1 a :Rectangle ; :width 2 ; :height 3 .
:r2 a :Rectangle ; :width 4 ; :height 4 .
"""

SHAPES = """
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:RectangleShape a sh:NodeShape ;
  sh:targetClass :Rectangle ;
  sh:rule :AreaRule , :SquareRule .

:AreaRule a sh:SPARQLRule ;
  sh:construct "CONSTRUCT { $this <http://example.org/area> ?a } WHERE { $this <http://example.org/width> ?w ; <http://example.org/height> ?h . BIND (?w * ?h AS ?a) }" .

:SquareRule a sh:TripleRule ;
  sh:condition [ sh:property [ sh:path :width ; sh:equals :height ] ] ;
  sh:predicate <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> ;
  sh:object :Square .

:Squares a sh:RuleSet ; sh:hasRule :SquareRule .
"""


def main() -> None:
    with Rudof() as rudof:
        rudof.read_data(DATA, RDFFormat.Turtle)
        rudof.read_shacl(SHAPES, ShaclFormat.Turtle)
        print(rudof.infer_shacl(ResultDataFormat.NTriples))
        print(rudof.infer_shacl(ResultDataFormat.NTriples, rule_sets=[":Squares"]))


if __name__ == "__main__":
    main()

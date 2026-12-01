"""Read the RDF of the microdata in an HTML page, then validate and query it.

With ``RDFFormat.Html``, rudof extracts the RDF of the microdata in the page.
The result is ordinary RDF data: ShEx, SHACL and SPARQL work on it as on Turtle.
"""

from pathlib import Path

from pyrudof import RDFFormat, Rudof, ShExFormat

HERE = Path(__file__).resolve().parent.parent

BASE = "http://example.org/people"

SCHEMA = """
prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
prefix schema: <http://schema.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
<http://example.org/people#Person> {
  schema:name rdf:langString ;
  schema:age xsd:integer
}
"""

SHAPEMAP = "<http://example.org/people#alice>@<http://example.org/people#Person>, <http://example.org/people#bob>@<http://example.org/people#Person>"

QUERY = """
prefix schema: <http://schema.org/>
select ?name where { ?person a schema:Person ; schema:name ?name } order by ?name
"""


def main() -> None:
    with Rudof() as rudof:
        rudof.read_data(input=HERE / "person.html", format=RDFFormat.Html, base=BASE)

        rudof.read_shex(SCHEMA, ShExFormat.ShExC)
        rudof.read_shapemap(SHAPEMAP)
        report = rudof.validate_shex()
        for entry in report:
            print(f"{entry.node} @ {entry.shape}: {entry.status}")

        rudof.read_query(QUERY)
        for row in rudof.run_query():
            print(row)


if __name__ == "__main__":
    main()

"""Choose the RDF that rudof reads from an HTML page: microdata, RDFa, or both.

The page has Alice in microdata and Bob in RDFa. ``HtmlExtraction.Both`` is the
default. It merges the RDF of the two in one graph.
"""

from pathlib import Path

from pyrudof import HtmlExtraction, RDFFormat, ResultDataFormat, Rudof

HERE = Path(__file__).resolve().parent.parent

BASE = "http://example.org/people"


def names(extraction: HtmlExtraction | None) -> list[str]:
    with Rudof() as rudof:
        rudof.read_data(
            input=HERE / "person_mixed.html",
            format=RDFFormat.Html,
            base=BASE,
            html_extraction=extraction,
        )
        ntriples = rudof.serialize_data(ResultDataFormat.NTriples)
    return sorted(name for name in ("Alice", "Bob") if f'"{name}"' in ntriples)


def main() -> None:
    print(f"default: {names(None)}")
    print(f"microdata: {names(HtmlExtraction.Microdata)}")
    print(f"rdfa: {names(HtmlExtraction.Rdfa)}")


if __name__ == "__main__":
    main()

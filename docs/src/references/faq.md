# FAQ

## Does rudof support ShEx?

Yes. rudof started as a ShEx implementation, and its scope grew later to SHACL and other RDF data models. Issue [#8](https://github.com/rudof-project/rudof/issues/8) tracks the supported ShEx features. rudof passes the validation tests of the [ShEx test suite](https://github.com/shexSpec/shexTest).

## Does rudof support SHACL?

Yes. Issue [#94](https://github.com/rudof-project/rudof/issues/94) tracks the SHACL support. rudof has two SHACL engines: a native engine for in-memory data, and a SPARQL engine, which runs SPARQL queries. See [shacl-validate](../cli_usage/shacl_validate.md).

## Does rudof support RDF 1.2?

Yes. rudof reads and writes triple terms, reifiers and base directions. It can also query them, validate them with ShEx and SHACL, and draw them. See [RDF 1.2](../guides/rdf12.md).

## What is the goal of the project?

rudof is a tool for RDF practitioners. It helps them to make sure that their RDF data has good quality, and to process RDF data and data shapes.

The project covers:

- RDF data, from files or SPARQL endpoints.
- Property graphs in YARS-PG syntax.
- Data models: ShEx, SHACL, DCTAP, PG-Schema and rdf-config.
- Tasks on them: get information, validate data, compare and convert data models, draw diagrams, and generate data.
- Rules: infer RDF triples with SPARQL 1.2 RL rules and SHACL 1.2 inference rules. See [infer](../cli_usage/infer.md).

These topics are out of scope at the moment:

- Other data types, such as XML and JSON, and their schema languages.
- Ontologies and OWL reasoning.
- RDF triple stores.

## Why is the name rudof?

- At first, the project was `shex-rs`, because it was a ShEx implementation.
- When the scope grew to SHACL, the name changed to `shapes-rs`.
- The first command line tool was `sx`, but that name was [already in use](https://github.com/rudof-project/rudof/issues/53) on Linux.
- The next name was `rdfsx`, but after a video tutorial, the team found that it was difficult to pronounce.
- In a call, [Jonas Smedegaard](http://dr.jones.dk/blog/) suggested `rudolf`: easy to pronounce, it contains `rdf`, and it is a nice character.
- Another RDF project already used `rudolf`, so the name became `rudof`: short and easy to pronounce.

Issue [#53](https://github.com/rudof-project/rudof/issues/53) has the discussion and the other names that the team considered.

## What is the history of the logo?

Yasunori Yamamoto and Masae Hosoda designed the logo at the [DBCLS BioHackathon 2024](https://2024.biohackathon.org/) in Fukushima, with input from Jose E. Labra. The logo combines [Rudolph the reindeer](https://en.wikipedia.org/wiki/Rudolph_the_Red-Nosed_Reindeer) with antlers based on the [RDF logo](https://es.m.wikipedia.org/wiki/Archivo:Rdf_logo.svg).

Issue [#107](https://github.com/rudof-project/rudof/issues/107) has more information about the logo.

## Where can I ask a question?

Use [GitHub Discussions](https://github.com/rudof-project/rudof/discussions). To report a bug, open an [issue](https://github.com/rudof-project/rudof/issues).

# CHANGE LOG
This ChangeLog follows the [Keep a ChangeLog guidelines](https://keepachangelog.com/).

<!-- Skeleton of the next release. Uncomment the sections used.
## [Unreleased]
### Added
- `rudof_viz`: three new backends write a diagram as a standalone, interactive HTML page: `D3Backend` ([D3](https://d3js.org)), `CytoscapeBackend` ([Cytoscape.js](https://js.cytoscape.org)) and `JointJsBackend` ([JointJS](https://www.jointjs.com)). The user can drag the boxes, zoom and pan. `VizEngine` has the new `D3`, `Cytoscape` and `JointJs` values, and `render_html_with_engine` writes the page ([#990](https://github.com/rudof-project/rudof/issues/990)).
- `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`: the new `html` result format of `data` and `shex`, and the `html` result format of `convert` with the `uml` mode, write an interactive diagram. `--viz-engine d3`, `cytoscape` or `jointjs` selects the library. The default is `d3` for `html` and `plantuml` for `svg` and `png`. This also works in `rudof shell`. Python has the new `VizEngine` enum and a `viz_engine` argument in `serialize_data`, `serialize_current_shex` and `convert_schemas`. WebAssembly has a `vizEngine` argument in `serializeData`, `serializeCurrentShex` and `convertSchemas` ([#990](https://github.com/rudof-project/rudof/issues/990)).
### Fixed
### Changed
### Removed
-->
## [Unreleased]

### Added

- `rudof_rdf`: `short_literals = true` in `[rdf.visualization]` draws the numbers and the booleans of an RDF graph as Turtle writes them, for example `1984` instead of `"1984"^^xsd:integer`.
- `rudof_rdf`, `rudof_viz`: `attach_reifiers = true` in `[rdf.visualization]` draws each reifier as a small hexagon on the border of the box of its triple term. A triple term can have several reifiers. It needs `embed_triple_terms = true`. `reifier_shape` and `reifier_style` change the shape and the colors. PlantUML draws squares.
- `rudof_rdf`: `predicate_nodes` in `[rdf.visualization]` draws the predicates of an RDF graph as nodes, so the diagram joins the triples that use a property with the triples that describe it. `"all"` draws all the predicates as nodes. `"described"` draws only the predicates that are also the subject or the object of a triple. The default is `"none"`, which does not change the diagrams.
- `rudof_cli`, `rudof_lib`: `rudof data --predicate-nodes none|all|described` selects the predicates that are nodes in a diagram. It goes before `predicate_nodes` in the configuration file. In the library, use `with_predicate_nodes`. `DataOperations::serialize_data` has a new parameter for it.
- `pyrudof`, `rudof_wasm`: `serialize_data` in Python has the argument `predicate_nodes`, and `serializeData` in JavaScript has the argument `predicateNodes`. In Python, the values are `PredicateNodes.NoNodes`, `PredicateNodes.All` and `PredicateNodes.Described`.
- `rudof_rdf`, `rudof_cli`: [RDF datasets](https://www.w3.org/TR/rdf12-concepts/#section-dataset). rudof reads the named graphs of TriG, N-Quads and JSON-LD, and writes them in these formats. SPARQL queries on data in memory can use `GRAPH`, `FROM` and `FROM NAMED` ([#1041](https://github.com/rudof-project/rudof/issues/1041)).
- `rudof_rdf`: `graph_names`, `has_named_graphs` and `named_graph` of `OxigraphInMemory` give the named graphs. `BuildRDF::add_triple_in_graph` adds a triple to a named graph. The implementations of `BuildRDF` must have this method ([#1041](https://github.com/rudof-project/rudof/issues/1041)).
- `rudof_rdf`, `rudof_viz`: the diagrams of RDF data draw each named graph as a figure around its triples. The name of the graph is a node on the border, so the triples about the graph start or end there. `named_graph_style`, `named_graph_outline`, `graph_name_style` and `graph_name_shape` in `[rdf.visualization]` change the figure. In the library, use `VisualRDFGraph::add_named_graph` ([#1041](https://github.com/rudof-project/rudof/issues/1041)).
- `rudof_viz`: `Shape::Group` is a box around any number of other boxes, in all the engines ([#1041](https://github.com/rudof-project/rudof/issues/1041)).
- Documentation: a [page](docs/src/guides/named-graphs.md) of the user manual about named graphs, and a table of the backends that support them ([#1041](https://github.com/rudof-project/rudof/issues/1041)).

### Changed

- `rudof_rdf`: the default version of the QLever Docker image is `0.7.0`. In this version, `GRAPH ?g` gives only the named graphs, as the SPARQL standard defines. Before, it also gave the default graph. rudof builds the indexes of its cache again, because QLever `0.7.0` refuses the old ones. If you set `index_dir` in `[rdf.qlever]`, delete that folder. To keep the old version, set `image_tag = "commit-a307781"` ([#1041](https://github.com/rudof-project/rudof/issues/1041)).
- `rudof_rdf`: if the QLever server stops at startup, the error shows the output of QLever. Before, it showed only that a port was not available ([#1041](https://github.com/rudof-project/rudof/issues/1041)).
- `rudof_rdf`: the triples of a named graph are not in the default graph. Before, rudof merged all the graphs of TriG, N-Quads and JSON-LD into one. Now a query without `GRAPH` or `FROM`, the validation with ShEx and SHACL, and the other commands read only the default graph. They show a warning if the data has named graphs, but a query does not. To query the named graphs as one graph, use `FROM` for each graph ([#1041](https://github.com/rudof-project/rudof/issues/1041)).
- `rudof_rdf`: `quads` of `OxigraphInMemory` also gives the quads of the named graphs. `len`, `is_empty` and `triples` are about the default graph ([#1041](https://github.com/rudof-project/rudof/issues/1041)).
- `rudof_lib`: `DataStats::Rdf` has the new field `named_graphs` ([#1041](https://github.com/rudof-project/rudof/issues/1041)).
- `rudof_mcp`: the server saves its state as N-Quads, to keep the named graphs. It also reads the state of older versions ([#1041](https://github.com/rudof-project/rudof/issues/1041)).
- `rudof_rdf`: the diagrams of RDF 1.2 graphs have a new default style. Each triple term is one box, and its reifiers are on the border. Before, a triple term was a small node with three arrows. For the old style, set `embed_triple_terms = false` in `[rdf.visualization]`. The configurations with `embed_triple_terms = true` or `merge_reifiers = true` also change: the first attaches the reifiers, and the second draws the triple terms as boxes. `attach_reifiers = false` and `embed_triple_terms = false` turn this off.
- `rudof_rdf`: the diagrams of RDF graphs draw numbers and booleans without their datatype, for example `1984`. This also applies to RDF 1.1 graphs. For the datatypes, set `short_literals = false` in `[rdf.visualization]`.
- `shapes_converter`: the conversion to HTML uses version 3 of the template engine [MiniJinja](https://docs.rs/minijinja/latest/minijinja/index.html). The default templates give the same pages. If you have your own templates, read the [list of changes of MiniJinja 3](https://github.com/mitsuhiko/minijinja/blob/main/UPDATING.md).
- `rudof_iri`, `rudof_rdf`: WebAssembly builds use version 0.4 of `getrandom`, through `oxigraph` 0.5.14 and `oxrdf` 0.3.6.
- `rudof_generate`, `rudof_cli`, `pyrudof`, `rudof_wasm`: the data generator uses version 0.10 of `rand`. A seed gives other values than before, for example other names and numbers. The same seed still gives the same data on each run.

### Fixed

- `rudof_rdf`: the output of RDF 1.2 data gives the same label to a blank node in all its places. Before, a blank node inside a triple term kept its old label, and the same node outside the triple term had a new one. So the output was a different graph.

## 0.3.57

### Added

- `shacl_testsuite`: a new command line runner for the W3C SHACL test suites. It shows a summary for each conformance criterion, the failed tests, or all the information of one test. `-p earl` writes the [implementation report](https://w3c.github.io/data-shapes/shacl12-test-suite/reports.html) for the W3C, and `-p earl-failed` writes a report with only the failed tests. The runner replaces the `earl_report` binary.
- `shacl`, `coshamo`: `sh:class`, `sh:datatype` and `sh:nodeKind` accept a list, as SHACL 1.2 defines. A value is valid if one member of the list accepts it, such as `sh:datatype ( xsd:string rdf:langString )`.
- `shacl`: `sh:equals`, `sh:disjoint`, `sh:lessThan` and `sh:lessThanOrEquals` accept a property path, as SHACL 1.2 defines, such as `sh:lessThan ( ex:contract ex:endDate )`. The conversion to CoShaMo reports these paths as unsupported.
- `shacl`: eight constraint components of SHACL 1.2: `sh:singleLine`, `sh:minListLength`, `sh:maxListLength`, `sh:uniqueMembers`, `sh:memberShape`, `sh:someValue`, `sh:rootClass` and `sh:uniqueValuesFor`. The two engines validate them. The diagrams show them. The conversion to CoShaMo reports them as unsupported.
- `shacl`: `sh:closed sh:ByTypes` of SHACL 1.2. It allows the properties of the classes of the node, of their superclasses, and of the shapes that target these classes. The conversion to CoShaMo reports it as unsupported.
- `shacl`: `sh:condition` of SHACL 1.2. A shape with conditions applies only to the focus nodes that conform to all of them. The conversion to CoShaMo returns an error for these shapes.
- `shacl`: annotations of constraints with reifiers, as in `sh:minCount 1 {| sh:severity sh:Info |}`. `sh:severity` and `sh:message` replace the values of the shape for one constraint. `sh:deactivated` disables one constraint, or one value of `sh:property`. The conversion to CoShaMo returns an error for a deactivated constraint, and reports the other annotations as unsupported.
- `rudof_rdf`: `SortedValuesPropertyParser`, a parser of the values of a property in a stable order. The `shacl` parser uses it, so the constraints of a shape always have the same order.
- `shacl`: explicit shape targets of SHACL 1.2. If the data has the triple `:n sh:shape :S`, the node `:n` is a target of the shape `:S`.
- Documentation: a page of the user manual with an example of each new constraint and target of SHACL 1.2 Core. The files are in `examples/shacl12`.
- `shacl`, `rudof_lib`, `rudof_cli`: [custom node expression functions](https://www.w3.org/TR/shacl12-node-expr/#custom-node-expressions) of SHACL 1.2. A shapes graph can declare list parameter functions and named parameter functions with `sh:bodyExpression`, and `shnex:arg` reads their arguments.
- `rudof_rdf`: `RecordParser`, a generic parser of a set of required and optional properties. The properties are data, so a program can build the parser at run time.
- `rudof_rdf`, `sparql_service`: `QueryRDF::query_ask_prebound` runs an `ASK` query with pre-bound variables, as `query_select_prebound` does for `SELECT` queries.
- `shacl`, `rudof_lib`, `rudof_cli`: [custom constraint components](https://www.w3.org/TR/shacl12-sparql/#sparql-constraint-components) of SHACL 1.2. A shapes graph can declare a `sh:ConstraintComponent` with parameters and SPARQL validators, and its shapes can use it as any other constraint.
- `rudof_rdf`: `prebind_query` returns the text of a SPARQL query with the values of its pre-bound variables, for endpoints.
- `shacl`, `rudof_lib`, `rudof_cli`: the option `--allow-service false` of `shacl-validate` and `validate` rejects the shapes with `SERVICE` in a SPARQL query. No query runs. The key `allow_service` of the section `[shacl]` does the same, also for `infer`. The default is `true`, as before.
- Documentation: the page of `shacl-validate` has a new section about SPARQL constraints, with an example.
- `shacl`, `rudof_lib`, `rudof_cli`: the SPARQL queries of a shapes graph can call the [functions](https://www.w3.org/TR/shacl12-sparql/#sparql-functions) that it declares with `sh:ListParameterExpressionFunction`. The constraints, the validators of constraint components, the node expressions and the SPARQL rules support these calls. `$arg0`, `$arg1` and the next variables give the arguments to the queries in the body of a function. The functions need data in memory. With a SPARQL endpoint, `rudof` returns an error.
- `rudof_rdf`: `QueryFunctions` adds functions to the SPARQL queries with pre-bound variables on data in memory.
- `rudof_rdf`, `sparql_service`: `merge_document` of `OxigraphInMemory` and `RdfData` merges triples as one document, with its own blank nodes. `blank_nodes_of` gives the blank nodes of a document that have a new label.
- `rudof_rdf`: `blank_node_conflicts` and `with_renamed_blank_nodes` of `OxigraphInMemory` find and rename the blank nodes that have the same label in two documents.
- `shacl`: the new module `ui` gives the order of the property shapes in a user interface, as [SHACL 1.2 UI](https://www.w3.org/TR/shacl12-ui/) defines it. It supports property groups, nested groups, property roles and the columns of a table. `shacl_testsuite` now runs the tests of type `sht:EvalOrder`, so it runs all the tests of the W3C suite.
- Documentation: a section about testing in the README, and a [page](docs/src/references/testing.md) of the user manual with the options of the runners of the SHACL and ShEx test suites.
- `srl_testsuite`: a new command line runner for the [W3C test suite of SPARQL 1.2 RL](https://github.com/w3c/data-shapes/tree/gh-pages/shacl12-test-suite/tests/sparql-rl). It shows a summary for each directory, the failed tests, or all the information of one test. `-p earl` writes the [implementation report](https://w3c.github.io/data-shapes/shacl12-test-suite/reports-srl.html) for the W3C. The regression test of `rudof_rl` uses this runner.

### Changed

- `shacl`: `IRNodeExpr::evaluate` has a `node_functions::Scope` argument in place of a map of variables. `Scope::from` converts a map.
- `rudof_lib`: `Table::table` has a new parameter, `sort_by`, with the order of the rows. Without a value, the severity sorts the rows.
- `shacl`: the enumeration `Value` has a new variant, `BlankNode`, with the label of the blank node.

### Fixed

- `shacl_testsuite`: each test of a file has its own result. Before, all the tests of a file failed if one of them failed. 20 tests of the SHACL 1.2 test suite are not in the list of known failures now.
- `shacl`: `sh:uniqueLang` uses the base direction of the literals. `"A"@ar`, `"A"@ar--ltr` and `"A"@ar--rtl` have different languages. Before, a shape with `sh:uniqueLang true` reported them as repeated.
- `shacl`: `sh:closed` on a property shape checks the value nodes of its path. Before, it checked the focus node.
- `shacl`: `shnex:instancesOf` accepts a node expression, as SHACL 1.2 defines, such as `[ shnex:instancesOf ( ex:Fruit ex:RedThing ) ]`. Before, it only accepted one IRI. If one of the classes is not an IRI, the evaluation fails, but the shapes graph is correct.
- `shacl`: inference rules evaluate SPARQL functions, SPARQL node expressions and `sh:sparql` constraints. Before, the queries had no solutions, so a SPARQL function was an error and a node always conformed to a condition with `sh:sparql`.
- `shacl_testsuite`: the runner compares the `xsd:decimal` values of a node expression by value, so `4` is equal to `4.0`. SPARQL does not define the form of the decimals that a function returns.
- `shacl`: `sh:targetNode` accepts a node expression with `sh:select` or `sh:sparqlExpr` if the query does not use `$this`. Before, it always gave an error.
- `shacl`: `$this` and the parameters had no value in some groups and subqueries of a SPARQL query, such as the parts of a `UNION`. [Pre-binding](https://www.w3.org/TR/shacl12-sparql/#pre-binding) now follows the definition of SHACL 1.2 in the SPARQL-based constraints, the constraint components and the node expressions. Queries with blank nodes are also much faster.
- `shacl`: a `sh:sparql` constraint can have its own `sh:severity`, as SHACL 1.2 defines. Before, `rudof` ignored it, and the results had the severity of the shape.
- `shacl`: a SPARQL query of the shapes without `sh:prefixes` uses the prefixes that the graph declares, as SHACL 1.2 defines. The graph is an instance of `owl:Ontology`, `sh:ShapesGraph`, `sh:RulesGraph` or `sh:DataGraph`. Before, only the inference rules did this.
- `shacl`: `sh:prefixes` and `owl:imports` can give the `owl:versionIRI` of a graph. A node expression can have more than one value for `sh:prefixes`.
- `shacl`: the RDF output of the shapes keeps the prefix declarations of a `sh:sparql` constraint. Before, it had `sh:prefixes` with the namespaces, without declarations.
- `rudof_rdf`, `shacl`, `rudof_lib`, `rudof_cli`: the property paths `p*` and `p?` of a SPARQL query on data in memory always match a term with itself, as SPARQL defines. Before, a query such as `SELECT ?x { :a :p* ?x }` had no solutions if `:a` was not a subject or an object in the data. The change also applies to the queries of SHACL shapes and SHACL rules.
- `shacl`, `rudof_lib`, `rudof_cli`: a SPARQL rule can read `$this` and its parameters in all the parts of its query, also if the focus node is a blank node. Before, a rule that had `$this` only in a `BIND`, a `FILTER` or the template inferred no triples, without an error.
- `rudof_lib`, `rudof_cli`, `rudof_mcp`: `shacl-validate --sort_by` sorts the table of the results. Before, the option had no effect, and the order of the rows could change between runs. By default, the most severe results are first. The messages of a result in several languages also have a fixed order.
- `shacl`, `rudof_lib`, `rudof_cli`: rudof can write shapes that have a triple term in `sh:hasValue`, such as `sh:hasValue <<( :a :p :b )>>`. Before, commands such as `rudof shacl` and `rudof convert` stopped with an internal error.
- `shacl`, `rudof_generate`, `rudof_lib`, `rudof_cli`: `sh:hasValue` and `sh:in` accept blank nodes. Before, a blank node in `sh:hasValue` was an error. In `sh:in`, rudof ignored the blank nodes of the list, so correct data had violations. The conversion of these shapes to ShEx now gives an error, because ShEx cannot represent them.
- `rudof_rdf`, `sparql_service`, `rudof_lib`, `rudof_cli`: blank nodes of different documents stay different when rudof merges the documents. Before, `_:b` in two files became one node, and the triples of the two nodes were mixed. If a session loads the same document again, its blank nodes are the same ones.
- `rudof_lib`, `rudof_cli`: a blank node of the shapes is not a blank node of the data if they come from different documents. Before, `sh:hasValue _:b` accepted any node with the label `_:b` in the data. The change also applies to the SHACL rules. If the shapes and the data are the same document, the blank nodes are the same ones.

## 0.3.56

### Added

- `shacl`, `rudof_lib`, `rudof_cli`: node expressions can call the 77 [SPARQL functions](https://www.w3.org/TR/shacl12-node-expr/#sparql-functions) of SHACL 1.2, such as `[ sparql:plus ( 38 4 ) ]`. Some functions read RDF 1.2 terms, such as `sparql:isTriple`, `sparql:subject`, `sparql:triple` and `sparql:langdir`. An argument without a value is unbound, and an error in an argument is an error of the expression, as the specification defines.
- `shacl`, `rudof_lib`, `rudof_cli`: SHACL shapes support RDF 1.2 triple terms. `sh:nodeKind` accepts `sh:TripleTerm`, and `sh:hasValue` accepts triple terms, such as `sh:hasValue <<( :a :p :b )>>`.

- `coshamo`, `shapes_converter`, `rudof_lib`, `rudof_cli`: the CoShaMo model supports the RDF 1.2 features of ShEx: constraints on triple terms, on the reifiers of a triple, on non-asserted triples and on base directions. The YAML syntax has the new keys `tripleTerm`, `reifiers`, `triple` and `direction`, the paths `nonAsserted ex:p`, and the values `nonAsserted` and `all` of `closed`. The conversions between ShEx, CoShaMo and UML diagrams keep these features. HTML pages show them.
- `coshamo`, `shapes_converter`, `rudof_lib`, `rudof_cli`: the conversion from ShEx or CoShaMo to SHACL supports the RDF 1.2 features. The reifiers use `sh:reifierShape` and `sh:reificationRequired` if possible. The other features use the node expressions of SHACL 1.2, and `sh:sparql` for a triple with any predicate. Recursion through a node expression is an error.
- `coshamo`, `shapes_converter`, `rudof_lib`, `rudof_cli`: the conversion from SHACL supports `sh:reifierShape` and `sh:reificationRequired`. It returns an error for node expressions.
- `coshamo`, `shapes_converter`, `rudof_lib`, `rudof_cli`: the conversion to SHACL supports an exact language, such as `[ @en ]`, with a node expression.
- `shapes_comparator`: the comparison of two shapes includes the constraints on the reifiers of a triple.
- `shapes_converter`, `rudof_lib`, `rudof_cli`: the UML diagrams draw the RDF 1.2 features. An arrow with reifiers has a node `{| |}` with a dashed line to each reifier. The arrows of the non-asserted triples are dashed. The lines `subject`, `predicate` and `object` join a triple term to its shapes. rudof can also read these diagrams. The new table `[shex2uml.reifiers]` changes the look of the node.
- Documentation: the user manual has new pages about [RDF 1.2](docs/src/guides/rdf12.md), [SHACL for RDF 1.2](docs/src/guides/shacl-rdf12.md) and [the conversion of schemas with RDF 1.2](docs/src/guides/convert-rdf12.md). The page about ShEx for RDF 1.2 has a small example for each feature. The files of the examples are in `examples/rdf12`.
- Documentation: a review of the rest of the user manual. Each command page has examples with their output, the current options and links to related pages. The page about shell completion tells how to install the scripts. The configuration reference has the missing keys of `[shex_validator]` and the six default endpoints. The review also corrects examples that did not work, for example the `[tap]` configuration, the conversion of `book.csv` and some Rust programs.

### Changed

- `rudof_rdf`: `oxigraph` is an optional dependency on all platforms, and the `sparql` feature turns it on. Before, a native build always had it. Now `rudof_rdf` and `shacl` do not depend on `oxigraph` if you use `default-features = false` ([#1033](https://github.com/rudof-project/rudof/issues/1033)).

### Fixed

- `rudof_viz`: PlantUML accepts the arrows that have a color such as `#C00000`. Before, it returned the error `No such color`.
- `shacl`: the shapes that rudof writes keep `sh:reifierShape` and `sh:reificationRequired`. Before, the writer removed them.
- `shacl`: a result of `sh:reifierShape` or `sh:reificationRequired` is about the focus node, with the object of the triple as `sh:value`. The results for the reifier are the `sh:detail` of the result. Before, the result was about the shape or the reifier, and the message had the text `{triple}`.

## 0.3.54
### Added

- `shex_ast`, `rudof_lib`, `rudof_cli`: the ShExC, ShExJ and ShExR parsers and writers support ShEx for RDF 1.2. 
  The new constructs are the triple term constraints `<<( S P O )>>`, `TRIPLE` and `<< S P O ~ R >>`, the reifier blocks `{| ... |}`, `ASSERTED`, `NONASSERTED`, `CLOSED NONASSERTED`, `CLOSED ALL`, triple terms as values, and base directions such as `@ar--rtl` ([#1031](https://github.com/rudof-project/rudof/issues/1031)).
- `shex_validation`, `shex_ast`, `rudof_lib`, `rudof_cli`: the validation with ShEx supports the constructs for RDF 1.2. A new test suite checks it, with the schemas in ShExC and in ShExJ. The schema is an error if it does not satisfy the new requirements, for example a negation in a cycle through a reifier block ([#1031](https://github.com/rudof-project/rudof/issues/1031)).
- `shex_ast`, `rudof_lib`, `rudof_cli`: a shape map can select triple terms, such as `<<( :a :p :b )>>@:S`. A triple pattern can contain triple terms with wildcards, such as `{ FOCUS rdf:reifies <<( _ :p _ )>> }`, and blank nodes ([#1031](https://github.com/rudof-project/rudof/issues/1031)).
- `rudof_rdf`: `Object::parse` reads literals and triple terms. Before, a literal stopped rudof ([#1031](https://github.com/rudof-project/rudof/issues/1031)).

### Changed

- `shex_validation`: `EXTRA` also applies to the incoming triples, as in shex.js. For example, `EXTRA :p { ^:p [ :a ] }` accepts other incoming `:p` triples ([#1031](https://github.com/rudof-project/rudof/issues/1031)).
- `shex_ast`: `TripleExpr::TripleConstraint` has the new fields `non_asserted` and `reifiers`, and its `predicate` is optional. `ShapeExpr` and `ObjectValue` have new variants for triple terms. The variants of `LanguageExclusion` have a base direction ([#1031](https://github.com/rudof-project/rudof/issues/1031)).
- `shex_ast`: a schema with a negation in a cycle through `EXTENDS` is an error, such as `:S EXTENDS @:T { :q NOT @:T }`. A node conforms to `:T` if it conforms to `:S`, so the result of such a schema is not defined ([#1031](https://github.com/rudof-project/rudof/issues/1031)).

### Fixed

- `shex_validation`: `EXTENDS` accepts more nodes that conform. An `AND` part of a shape that another shape extends ignores the properties that it does not mention, if it is not closed. `EXTRA` in a shape with `EXTENDS` accepts the values that do not conform to a referenced shape ([#1031](https://github.com/rudof-project/rudof/issues/1031)).
- `rudof_rdf`, `shex_ast`: the results show a triple term as `<<( s p o )>>`, with prefixes. Before, they showed `<< s p o >>`, which is a reifier in Turtle ([#1031](https://github.com/rudof-project/rudof/issues/1031)).
- `shex_ast`: the ShExJ writer adds `"type": "SemAct"` to the semantic actions. A `LiteralStemRange` without `exclusions` in ShExJ is an error, not a panic ([#1031](https://github.com/rudof-project/rudof/issues/1031)).
- `shex_ast`: the ShExC writer adds a space between two `EXTRA`. Before, a schema with several `EXTRA` could have an incorrect text ([#1031](https://github.com/rudof-project/rudof/issues/1031)).


## 0.3.53
### Added
- `coshamo`, `shapes_converter`: a ShEx schema with triple terms, reifiers or `NONASSERTED` gives an error that names the construct, because the model does not have it ([#1031](https://github.com/rudof-project/rudof/issues/1031)).
- `coshamo`: the CoShaMo model has the start shape of a ShEx schema. It is the key `start` in the YAML syntax, and `CoShaMo::start` returns it. The conversions from ShEx and to ShEx keep it ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `coshamo`, `shapes_converter`: the conversions keep the order of the properties, the values and the operands of `OR` and `AND`. Before, a property in `EXTRA`, a repeated predicate or a choice was after the other properties, and the values and the operands were in alphabetical order. The diagrams, the HTML pages, ShEx, DCTAP and rdf-config have the order of the source. The YAML syntax has the new key `order` for the shapes that need it ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `coshamo`: the conversion from ShEx to SHACL writes `sh:order` in the property shapes of a shape with several predicates. The conversion from SHACL sorts the property shapes by `sh:order` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: `OrderValue::to_decimal` returns the number of a `sh:order` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: `AND`, `OR` and `NOT` are nodes in the UML diagrams, with a line to each operand. A small expression without shapes, such as `xsd:string OR xsd:integer`, is text in the box. `CLOSED`, `EXTRA`, the target classes and the start shape are also in the diagrams. The groups of properties that are not small are nodes `EACH OF` and `ONE OF` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: the new keys `collapse_expressions`, `max_collapsed_operands` and `keyword_color` of `[shex2uml]` change the text of the boxes. The new tables `and`, `or`, `not` and `group` change the shapes and the colors of the operators ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: `Uml2CoShaMo` converts a UML diagram to a CoShaMo model. A new test suite has pairs of models and diagrams ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `rudof_viz`: new shapes for operators and for boxes without a title, connectors without an arrow, and texts with colors. A color can be a number such as `#E97132`. `read_plantuml` reads the class diagrams that rudof writes ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `coshamo`: `Shape::conjuncts` returns the shapes of a conjunction as the source wrote them. `Path::parse` and `Value::parse` read the text of a path and of a value ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `rudof_lib`, `rudof convert` and the Python, WebAssembly and Emacs bindings: `uml` is a new input mode, with the format `plantuml`. It converts the UML diagrams of rudof to the other languages ([#1025](https://github.com/rudof-project/rudof/issues/1025)).

### Fixed
- The release has the Windows binary again. Its build uses the prebuilt LadybugDB library ([#1025](https://github.com/rudof-project/rudof/issues/1025)).

### Changed
- `coshamo`: `sh:order` is not an unsupported feature in the conversion from SHACL to CoShaMo. The sets of the model, such as the ones of `ValueConstraint::Or` and `Shape::expressions`, are an `OrderedSet`. `Shape::members` returns the properties and the triple expressions together, in their order ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `coshamo`, `shapes_converter`: a schema with `start` is not an error in the conversion from ShEx to CoShaMo. The other languages do not have a start shape. A start shape without a label is an obstacle in the conversions to them ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: `CoShaMo2Sparql` uses the start shape of the model if the caller gives no shape ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: in the UML diagrams, only `EXTENDS` is a generalization. `:Employee @:Person AND { ... }` has a node `AND`. In the HTML pages, `:Person` is a constraint of `:Employee`, not a parent ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: the lines of the UML diagrams are similar to ShEx, for example `:name xsd:string ?`. The node kinds are in uppercase ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `rudof_viz`: `Color::name` returns a `Cow<str>` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).

### Removed
- `coshamo`: `ShEx2CoShaMo::add_start`. Use `CoShaMo::start` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: the types `Uml`, `UmlClass`, `UmlComponent` and the other types of that model. `CoShaMo2Uml::diagram` returns a `rudof_viz::Diagram` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).

## 0.3.52
### Added
- `rudof_lib`, `rudof convert` and the Python, WebAssembly and Emacs bindings: `rdf-config` is a new input and output mode, with the format `yaml`. The conversion reads the prefixes from the file `prefix.yaml` in the folder of the model. With an output folder (`-t`), it writes the files `model.yaml` and `prefix.yaml` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `coshamo`: `RdfConfig2CoShaMo` converts rdf-config models to CoShaMo, and `coshamo2rdf_config` converts CoShaMo to rdf-config. `CoShaMo::rdf_config_obstacles` lists the parts of a model that rdf-config cannot represent. The new feature `rdf-config` contains these conversions, and it is on by default ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `rdf_config`: `RdfConfigModel::model` returns the subjects, the predicates and the objects of a document, and `RdfConfigModel::from_model` makes a document from them. `RdfConfigModel::with_prefixes` reads the prefixes of a `prefix.yaml` file. The prefixes can also be a second YAML document after the model ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `coshamo`, `shapes_converter`, `shapes_comparator`, `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`: the CoShaMo model has property paths, such as `ex:p/ex:q*`. It also has the constraints `uniqueLang`, `equals`, `disjoint`, `subsetOf`, `lessThan` and `lessThanOrEquals`. The model converts them from SHACL and to SHACL. UML diagrams, HTML pages and `compare` show them. SPARQL queries have the property paths. ShEx and DCTAP do not have these features, so the conversion to these languages is an error that lists them. `CoShaMo::shex_obstacles` returns this list before the conversion ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `coshamo`: `ShEx2CoShaMo::add_start` returns the label of the start shape of a schema, and adds the start shape to the model if it has no label ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `coshamo`, `shapes_converter`: the conversions from ShEx accept references to triple expressions such as `&:e`. The option `ConversionOptions::with_outline` skips the value constraints that the model cannot represent, for diagrams and queries ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: `CoShaMo2Uml`, `CoShaMo2Html` and `CoShaMo2Sparql` convert CoShaMo models to UML, HTML and SPARQL. The diagrams and the pages accept groups, choices, inverse properties, all the node constraints, logical operators, shapes without a label, and constraints about the node itself. Before, some of these schemas were an error, and others stopped rudof ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `rudof_lib`, `rudof convert` and the Python, WebAssembly and Emacs bindings: `coshamo` is a new input and output mode, with the format `yaml`. `dctap` is a new output mode, with the format `csv`. All the conversions between ShEx, SHACL, DCTAP and CoShaMo are available. SHACL, DCTAP and CoShaMo also convert to UML, HTML and SPARQL ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `rudof_lib`, `rudof dctap` and the bindings: the new result format `csv` writes a DCTAP profile as CSV ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `coshamo`: `Dctap2CoShaMo` converts DCTAP profiles to CoShaMo, and `coshamo2dctap` converts CoShaMo to DCTAP. `CoShaMo::dctap_obstacles` lists the parts of a model that DCTAP cannot represent. The new feature `dctap` contains these conversions, and it is on by default ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `dctap`: `DCTap::write_csv` writes a profile as CSV. The reader accepts the value constraint types `IRIstem`, `languageTag`, `minLength`, `maxLength`, `minInclusive`, `minExclusive`, `maxInclusive` and `maxExclusive`. Before, it ignored them. A cell of `extendsID` can have several shapes ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `coshamo`, `shapes_converter`, `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`, `emacs-rudof`: the conversions between ShEx and SHACL keep labels and comments. `rdfs:label` in ShEx is `sh:name` in SHACL, and `rdfs:comment` is `sh:description`. The conversions also accept `EXTENDS`, if the shapes do not have the same predicates. In the CoShaMo model, shapes have the new keys `extends`, `label`, `comment` and `annotations`, and properties have the last three. The conversion from ShEx keeps the order of the properties ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `coshamo`: this new crate contains CoShaMo, the Common Shapes Model. CoShaMo is one data model for ShEx schemas and SHACL shapes graphs. It has a YAML syntax. The crate converts ShEx and SHACL to CoShaMo, and CoShaMo to ShEx and SHACL. It supports these constraints: datatypes, node kinds, classes, facets, cardinalities, and value sets with stems and languages. It also supports nested shapes, logical operators, inverse paths, closed shapes, target classes and references to shapes. The model has the additive triple expressions of ShEx: `EXTRA`, repeated predicates, `|` and groups with a cardinality. In SHACL, they become `sh:qualifiedValueShape`, `sh:hasValue` and `sh:or`. A conversion gives an error for each feature that it does not support. `CoShaMo::shacl_obstacles` lists the parts of a schema that SHACL cannot represent, such as `( :p . ; :q . )*`. Use it before the conversion ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_comparator`, `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`: `compare` accepts SHACL shapes graphs, so you can compare a ShEx schema with a SHACL shapes graph. In `rudof compare`, use `--mode1 shacl` or `--mode2 shacl` with an RDF format such as `--format2 turtle`. Before, rudof stopped with a panic ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `coshamo`, `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`: `convert` converts ShEx schemas to SHACL shapes graphs, for example with `rudof convert -m shex -x shacl -r turtle` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: `Targets2ShapeMap` converts the targets of a SHACL shapes graph to a ShEx shape map, and `ShapeMap2Targets` converts a ShEx shape map to SHACL targets. A new test suite checks that the same nodes conform before and after a conversion between ShEx and SHACL ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `coshamo`, `shapes_converter`, `shapes_comparator`, `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`: the conversion from SHACL to ShEx accepts `sh:deactivated`, and property shapes outside a node shape. A deactivated shape has no constraints in ShEx. A property shape becomes a shape with one property, and its targets become part of the shape map. `compare` accepts these shapes too. `sh:deactivated` with a node expression is still an error ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`, `emacs-rudof`: you can convert the targets of SHACL shapes to a ShEx shape map, and a shape map to targets. The new output mode `shapemap` extracts the targets, for example `rudof convert -m shacl -x shapemap`. The new option `--shapemap` of `rudof convert` adds the targets to the SHACL shapes of a ShEx schema. In `rudof_lib`, use `ResultConversionMode::ShapeMap` and `with_shapemap`. In `pyrudof` and `rudof_wasm`, `convert_schemas` and `convertSchemas` have the new parameter `shapemap`. In Emacs, use the new function `rudof-convert-schema` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: `IRSchema::add_targets` adds targets to a shape of a compiled shapes graph ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: the new `rules` module runs the [SHACL 1.2 inference rules](https://www.w3.org/TR/shacl12-rules/) of a shapes graph. It supports triple rules, SPARQL rules, rule templates, rule sets with `sh:hasRule` and `sh:includesRuleSet`, `sh:layer`, `sh:order`, `sh:runOnce`, `sh:condition`, `sh:deactivated`, `sh:ruleProcessor`, `sh:expectedPredicate` and temporary triples. `rules::infer` and `rules::infer_with` return the inferred triples, and `rules::entail` adds them to the data graph. If the shapes graph has `sh:entailment`, the test suite runner and `rudof_lib` run the rules before the validation. The test suite runner also supports tests that expect `sht:Failure`. The shapes graph keeps its rules in the `rules` field of `ASTSchema` and `IRSchema`. 33 of the 36 inference rules tests of the W3C SHACL 1.2 test suite pass. The other 3 need the `sparql:multiply` function.
- `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`: rudof runs SHACL 1.2 inference rules. `Rudof::infer_shacl` writes the inferred triples into any `RdfSink`, and `Rudof::serialize_shacl_inference` writes them in an RDF format. `with_rule_sets` runs only the rules of some rule sets. `rudof infer` has the new `--shapes`, `--shapes-format`, `--rule-set` and `--shacl` options. In `rudof shell`, `infer --shacl` uses the shapes loaded in the session. Python has `infer_shacl`, and JavaScript has `inferShacl`. The SHACL validation runs the rules of `sh:entailment sh:RulesEntailment` before it validates the data.
- `shacl`, `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`: `rudof shacl` draws SHACL shapes graphs with the new `plantuml`, `svg`, `png` and `html` result formats, in the same way as `rudof shex` draws ShEx schemas. Each shape is a class box with its targets and node constraints, and a line for each property shape, such as `:name : xsd:string ?`. A `sh:node` reference is an arrow labelled with the path, a `sh:qualifiedValueShape` is an arrow with the qualified cardinality, and `sh:or`, `sh:and`, `sh:xone` and `sh:not` are small boxes. The new `[shacl.visualization]` table sets the colors, and the new `--viz-engine` option selects the engine. In `shacl`, the new `visualizer` module has `VisualShaclSchema` and `ShaclVisualizationConfig`, and `ShaclConfig` has a `visualization` field. In `rudof_lib`, `ShaclFormat` has the `PlantUML`, `Svg`, `Png` and `Html` variants, which cannot be read, and `serialize_shacl_shapes` has a `with_viz_engine` method. The `serialize_shacl_schema` method of `ShaclOperations` takes a `viz_engine` argument. The `serialize_shacl` method in Python and `serializeShacl` in JavaScript take a visualization engine too.
- `pgschema`, `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`: `rudof pgschema` draws PG-Schemas with the new `plantuml`, `svg`, `png` and `html` result formats, in the same way as `rudof shex` draws ShEx schemas. Each node type is a class box with its type name and labels, and a line for each property in the PG-Schema syntax. A reference such as `@PersonType` in the labels is a generalization arrow. Each edge type is a box between the boxes of its endpoints. The `[pg.visualization]` table also applies to schemas, and the new `--viz-engine` option selects the engine. In `pgschema`, the `visualizer` module has `VisualPGSchema`. In `rudof_lib`, `PgSchemaFormat` has the `PlantUML`, `Svg`, `Png` and `Html` variants, which cannot be read, and `serialize_pg_schema` has a `with_viz_engine` method. The `serialize_pgschema` method of `PgSchemaOperations` takes a `viz_engine` argument. The `serialize_pgschema` method in Python and `serializePgschema` in JavaScript take a visualization engine too.
- `pgschema`, `rudof_lib`, `rudof_cli`, `rudof_mcp`, `pyrudof`, `rudof_wasm`: rudof draws property graphs with the `plantuml`, `svg`, `png` and `html` result formats of `data`. Each node and each edge is a box like a UML class. The box has the identifier and the labels at the top, and a line for each key with its values below. An edge box is between the source and the target of the edge. The new `[pg.visualization]` table of the configuration sets `node_style`, `edge_style` and `show_ids`. In `pgschema`, the new `visualizer` module has `VisualPGGraph` and `PgVisualizationConfig`. In `rudof_viz`, the Graphviz and web backends take the colors of a class box from the style rule of its stereotype, a line break in a compartment starts a new line, and PlantUML gets no colon after a connector without a label.
- `rudof_rl`: a new crate for [SPARQL 1.2 RL](https://www.w3.org/TR/sparql12-rl/), the SPARQL rule language. It parses rule sets, checks that they are well formed, stratifies them and infers the new triples. It reads the base graph from any `NeighsRDF` graph of `rudof_rdf`. It writes the inferred triples into any `BuildRDF` graph or into an `RdfSink` of `rudof_rdf_sink`. It passes the SPARQL 1.2 RL test suite, which is a git submodule in `rudof_rl/tests/data-shapes`. `IMPORTS` is not supported yet ([#1014](https://github.com/rudof-project/rudof/issues/1014)).
- `rudof_cli`: the new `infer` command infers RDF triples from data with SPARQL 1.2 RL rules. `-R` gives the rules, `--rules-format` their format and `--inference-strategy` the strategy. The only strategy now is `naive`. The data options are the same as in `query`. `-r` and `-o` select the RDF format and the file of the inferred triples. `--result-endpoint` sends them to a SPARQL Update endpoint instead. In `rudof shell`, the rules stay loaded, and `reset rules` clears them ([#1014](https://github.com/rudof-project/rudof/issues/1014)).
- `rudof_lib`: `Rudof` loads SPARQL 1.2 RL rules with `load_rules`, and infers triples from the loaded data with `infer` into any `RdfSink`. `serialize_inference` writes them in an RDF format. The new `RulesFormat`, `InferenceStrategy` and `RulesError` types support these methods ([#1014](https://github.com/rudof-project/rudof/issues/1014)).
- `rudof_rl`: `RuleSetIR::infer_with` takes an `InferenceStrategy`, and `RuleSetIR::prefixmap` returns the prefixes of the rule set ([#1014](https://github.com/rudof-project/rudof/issues/1014)).
- `pyrudof`, `rudof_wasm`: `read_rules`, `infer` and `reset_rules` in Python, and `readRules`, `infer` and `resetRules` in WebAssembly. `infer` returns the inferred triples in an RDF format. Python has the new `RulesFormat` and `InferenceStrategy` enums and the `RulesError` exception ([#1014](https://github.com/rudof-project/rudof/issues/1014)).
- `rudof_mcp`: the new `infer_rdf` tool infers triples from the loaded data with SPARQL 1.2 RL rules. It returns the inferred triples and their count. `reset_session_state` has the new `rules` target ([#1014](https://github.com/rudof-project/rudof/issues/1014)).
- `rudof_rdf`, `rudof_cli`: the new `merge_reifiers` key of `[rdf.visualization]` draws a reifier as the triple term that it reifies. The triples of the reifier start or end at the triple term, and rudof does not draw the reifier node. This works with and without `embed_triple_terms`. The new `examples/rdf12/merge_reifiers.toml` file turns it on. `RDFVisualizationConfig` has the `with_merge_reifiers` and `merge_reifiers` methods ([#1009](https://github.com/rudof-project/rudof/issues/1009)).
- `shacl`: the `sh:ShapeClass` type of SHACL 1.2 declares a node shape that is also a class. Its instances, and the instances of its subclasses, are its focus nodes ([#762](https://github.com/rudof-project/rudof/issues/762)).
- `rudof_viz`, `rudof_rdf`, `rudof_cli`: the new `embed_triple_terms` key of `[rdf.visualization]` draws each RDF 1.2 triple term as one box. The box contains the subject, an arrow with the predicate, and the object. The subject and the object are the same nodes as in the rest of the graph, and an asserted triple term is drawn once, as the arrow in its box. Nested triple terms are nested boxes. Every node is drawn once. In the D3, Cytoscape.js and JointJS pages, the boxes of triple terms that share a node overlap, and you can drag a box with its subject and object. PlantUML and Graphviz draw such a second triple term as a small box with dashed lines to its parts. By default, an asserted triple term has a solid blue outline, and a non-asserted one has a dashed gray outline. The new `asserted_triple_term_style`, `non_asserted_triple_term_style`, `asserted_triple_term_outline` and `non_asserted_triple_term_outline` keys change this. If the predicate of a triple term is the subject of other triples, rudof keeps the old drawing for that triple term. In `rudof_viz`, the new `Shape::Triple` and `TripleParts` describe this box, `Diagram::nesting` tells backends that can only nest boxes where to draw each box, `StyleRule` and `BoxStyle` have a `line_style` for dashed or dotted outlines, and `Color` has `LightGray` ([#1003](https://github.com/rudof-project/rudof/issues/1003)).
- `shacl`: property shapes support `sh:values` and `sh:defaultValue` of SHACL 1.2. The output nodes of the `sh:values` node expression are value nodes too. If a focus node has no value nodes, the output of `sh:defaultValue` gives them. Both need a predicate path ([#1004](https://github.com/rudof-project/rudof/issues/1004)).
- `shacl`: the SHACL-SPARQL node expressions `sh:select` and `sh:sparqlExpr`, with `sh:prefixes`. `$this` holds the focus node. They need a data graph that answers SPARQL queries, and they cannot bind `$this` to a blank node ([#1004](https://github.com/rudof-project/rudof/issues/1004)).
- `rudof_viz`, `rudof_lib`, `rudof_cli`: the new `[viz]` table of the configuration file sets how diagrams look. `layout` places the boxes with a force layout, or with the Graphviz `layered`, `circular` or `radial` layouts. `edges` sets the shape of the connectors: `straight`, `curved`, `spline`, `polyline` or `orthogonal`. `direction` and `spacing` are also available. `[viz.d3]` holds the settings of D3 only, such as `physics`. For now, only the `d3` engine reads `[viz]`. Its page runs Graphviz in the browser, so it needs no `dot` command. In `rudof_viz`, `VizConfig` holds these settings, and `render_html_with_config` uses them ([#994](https://github.com/rudof-project/rudof/issues/994)).
- `rudof_viz`, `rudof_lib`, `rudof_cli`: the `graphviz` and `plantuml` engines read the `[viz]` table. Graphviz uses `layout`, `edges`, `direction` and `spacing`. PlantUML uses `direction`, `spacing`, and the `orthogonal` and `polyline` values of `edges`. `spacing` is now unset by default, so each engine keeps its own default. In `rudof_viz`, `GraphVizBackend` and `PlantUmlBackend` have a `with_config` method, and the new `render_with_config` and `render_image_with_config` functions use a `VizConfig` ([#995](https://github.com/rudof-project/rudof/issues/995)).
- `rudof_viz`, `rudof_lib`, `rudof_cli`: the `cytoscape` and `jointjs` engines read the `[viz]` table. Their pages run Graphviz in the browser for the `layered`, `circular` and `radial` layouts, like the `d3` page, so the three pages place the boxes in the same way. With `force`, Cytoscape.js uses its `cose` layout. In `rudof_viz`, `CytoscapeBackend` and `JointJsBackend` have the `with_config` and `with_graphviz_url` methods ([#996](https://github.com/rudof-project/rudof/issues/996)).
- `rudof_lib`, `rudof_cli`, `rudof_mcp`, `pyrudof`, `rudof_wasm`: `html` data also gives the RDF of the JSON-LD `<script>` elements of the page. `html_extraction` and `--html-extract` take `microdata`, `rdfa`, `jsonld` or `any`. The default is `any`, which merges the three in one graph ([#986](https://github.com/rudof-project/rudof/issues/986)).
- `rudof_jsonld`: a new crate and command line tool that extract RDF from the JSON-LD `<script>` elements of HTML documents. It follows the HTML content algorithms of JSON-LD 1.1, and passes the HTML tests of the JSON-LD test suite. It writes into any `BuildRDF` graph of `rudof_rdf` ([#986](https://github.com/rudof-project/rudof/issues/986)).
- `rudof_microdata`: a new crate and command line tool that extract RDF from the microdata in HTML documents. It follows the W3C [Microdata to RDF](https://w3c.github.io/microdata-rdf/) specification and passes its test suite. It writes into any `BuildRDF` graph of `rudof_rdf` ([#983](https://github.com/rudof-project/rudof/issues/983)).
- `rudof_rdfa`: a new crate and command line tool that extract RDF from the RDFa in HTML documents. It follows RDFa Core 1.1 and HTML+RDFa 1.1, and passes the tests of the RDFa test suite for HTML5. It writes into any `BuildRDF` graph of `rudof_rdf` ([#984](https://github.com/rudof-project/rudof/issues/984)).
- `rudof_lib`, `rudof_cli`, `rudof_mcp`, `pyrudof`, `rudof_wasm`: `html` data also gives the RDF of the RDFa in the page. By default, rudof merges the microdata and the RDFa in one graph. The `[rdf] html_extraction` key of the configuration selects the RDF to read. The `--html-extract` option, `LoadDataBuilder::with_html_extraction`, the `html_extraction` argument of `read_data` in Python and the `html_extraction` parameter of the MCP tool override it for one load ([#984](https://github.com/rudof-project/rudof/issues/984)).
- `rudof_rdf`: `XsdVocab` has the `xsd:time`, `xsd:gYearMonth`, `xsd:gYear` and `xsd:duration` datatypes ([#983](https://github.com/rudof-project/rudof/issues/983)).
- `rudof_lib`, `rudof_cli`, `rudof_mcp`, `pyrudof`, `rudof_wasm`, `emacs-rudof`: the `html` data format reads the RDF of the microdata in HTML pages. Validation, queries and the other data commands use this data in the same way as other RDF data. This also works in `rudof shell`. When rudof dereferences a URI that returns `text/html`, it reads the microdata of the page ([#983](https://github.com/rudof-project/rudof/issues/983)).
- `rudof_rdf`, `sparql_service`: the new `query_select_prebound` method of `QueryRDF` runs a SELECT query with variables pre-bound to terms, blank nodes included. In-memory graphs support it. It returns `None` for SPARQL endpoints and for `RdfData` with endpoints ([#891](https://github.com/rudof-project/rudof/issues/891)).
- Releases have a binary for Linux on aarch64, `rudof_X.Y.Z_aarch64_linux_gnu`, next to the x86_64 one.

### Fixed
- `rudof_cli`, `rudof_mcp`: crates.io gets the new versions of these crates again. The last ones were 0.3.42, because `rudof_mcp` had a dependency without a version ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: the creation time in the HTML pages shows the month. Before, the text was `2026-&m-26` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: UML diagrams show both numbers of a cardinality such as `{2,5}`, and accept `{2}` and `{2,}`. Inverse properties have the prefix `^`. The classes of a diagram and the shapes of the HTML pages are always in the same order. The HTML pages of shapes without a prefix have a correct file name ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `rudof convert`: `-r plantuml` does not panic ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: the conversion from DCTAP to ShEx uses the columns `valueNodeType` and `note`, and patterns. Before, it ignored the columns, and it gave an error for a pattern. The values of a picklist are literals if they do not look like IRIs. Before, `red` became the IRI `<http://default/red>`. Several rows of the same shape can be in different places. A name can be a full IRI, such as `<http://example.org/a>` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `dctap`: the reader removes the spaces around the values of a picklist ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shex_ast`: the ShExC parser keeps the annotations of a group with `|`, such as `( :p . | :q . ) // rdfs:label "a"`. Before, it ignored them ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: rudof reads `sh:name` and `sh:description` in node shapes. Before, rudof ignored them ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shex_ast`: rudof writes a comma between the associations of a compact shape map. Before, rudof could not read a shape map that it wrote, if it had more than one association. rudof also writes booleans, dates, language tags and other datatypes in triple patterns. Before, it stopped with a panic ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: rudof writes the datatype or the language tag of literals in `sh:minInclusive`, `sh:maxInclusive`, `sh:minExclusive`, `sh:maxExclusive`, `sh:hasValue` and `sh:message`. Before, `rudof shacl -r turtle` wrote `sh:minInclusive "18"`. No number satisfies that constraint ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shex_ast`: the ShExC parser keeps the two cardinalities of a group with one expression, such as `( :p . {2} )*`. Before, it read this group as `:p . *` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shex_ast`: ShExC patterns accept the character classes `\d`, `\s`, `\w` and `\p{L}`, and their negations. The ShExC grammar does not include them, but ShExJ and SHACL patterns use them. rudof also writes valid ShExC for patterns that contain line breaks or `\/` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: rudof writes the values of `sh:in` as an RDF list. It keeps their datatypes and language tags. Before, `rudof shacl -r turtle` wrote one `sh:in` triple for each value. That is not valid SHACL ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `rbe`, `shex_validation`: a ShEx shape can have more than one optional triple constraint on a predicate. Each value must match one of these constraints. Before, `{ :p [ :b ] ? ; :p [ :c ] ? }` accepted a node that had only `:p :d` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shex_validation`: `EXTRA :p` has no effect if the shape has no triple constraint on `:p`. A `CLOSED` shape then rejects `:p` triples, as the ShEx specification says. Before, `CLOSED EXTRA :p { :q . }` accepted them ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `rudof_rdf`, `sparql_service`: a `CLOSED` ShEx shape without outgoing properties rejects a node that has outgoing triples. Examples of these shapes are `CLOSED { }` and `CLOSED { ^:p . }`. Before, these shapes accepted the node ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: rudof reads `sh:group` in property shapes. Before, rudof ignored it and did not write it ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `rudof_rdf`: `xsd:boolean` and `xsd:dateTime` literals keep their lexical form. Before, `"1"^^xsd:boolean` did not match itself in `sh:hasValue`, `sh:in` and ShEx value sets ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shex_ast`: `[ @~ - @en ]` and `[ . - @en ]` have different meanings. The first one accepts only values with a language tag. The second one also accepts other values. Before, the first one accepted numbers and IRIs, and rudof wrote the second one as the first one ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: the value `"*"` of `sh:languageIn` matches all languages. Before, rudof ignored this value, and no literal was valid ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: rudof writes the values of `sh:ignoredProperties` as an RDF list. Before, `rudof shacl -r turtle` wrote one triple for each property. rudof could not read that result ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: rudof writes the values of `sh:languageIn` as an RDF list. Before, `rudof shacl -r turtle` wrote one triple for each language. rudof could not read that result ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: rudof writes the values of `sh:and`, `sh:or` and `sh:xone` as RDF lists. Before, `rudof shacl -r turtle` wrote one triple for each shape. That is not valid SHACL. rudof also writes the `sh:property` triples of property shapes. Before, it did not write them ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: `sh:in` and `sh:hasValue` ignore the case of language tags. For example, `"a"@en-us` in the data matches `"a"@en-US` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shex_ast`: a ShEx value set matches `xsd:dateTime` literals. It also matches strings, booleans and invalid literals that have an explicit datatype, such as `"a"^^xsd:string`. Before, a value set did not match these values ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: the conversion from SHACL to ShEx gives a correct schema or an error. Before, it could write an incorrect schema without a warning. The conversion supports `sh:closed`, and more than one property shape with the same path. It also supports `sh:and`, `sh:or`, `sh:xone`, `sh:not`, facets such as `sh:pattern`, and constraints of node shapes such as `sh:nodeKind`. A property with `sh:class` accepts nodes that also have other types. The conversion gives an error for `sh:deactivated` and for property shapes outside a node shape ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_comparator`: the comparison of a shape with only one property reports that property. Before, the result was empty ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: a SPARQL-based constraint (`sh:sparql` with `sh:select`) now validates blank focus nodes. Before, the validation failed with the parse error `expected UNDEF`, because rudof wrote the focus node into a `VALUES` clause, which cannot hold a blank node. rudof now pre-binds `$this` to a blank focus node. The 21 blank focus node tests of the W3C SHACL 1.2 `scope-interactions` tests pass now. The new rudof test suite in `shacl/tests/rudof-test-suite` has the examples of the issue ([#891](https://github.com/rudof-project/rudof/issues/891)).
- `shacl`, `rudof_rdf`: more SHACL-SPARQL cases work with blank focus nodes. `BIND ($this AS ?x)` now binds `?x` to a blank focus node. The node expressions `sh:select` and `sh:sparqlExpr` now accept blank nodes in `$this` and in the scope variables. A `sh:sparql` query with `MINUS`, with `VALUES` for `$this`, or with `AS $this` is now a failure, as the SHACL-SPARQL specification requires. `query_select_prebound` now returns only the variables that the query projects. 4 more W3C SHACL tests pass ([#1023](https://github.com/rudof-project/rudof/issues/1023)).
- `rudof_rdf`: the `asserted_triple_shape` and `unasserted_triple_shape` keys of `[rdf.visualization]` now set the shape of triple terms. Before, rudof ignored them. The manual now gives their real values, `"cloud"` and `"rectangle"`, in lowercase ([#1003](https://github.com/rudof-project/rudof/issues/1003)).
- `rudof_rdf`: JSON-LD data now resolves relative IRIs, such as `"@id": ""`, against the base IRI. Before, rudof ignored the base and dropped the triples with relative IRIs ([#986](https://github.com/rudof-project/rudof/issues/986)).

### Changed
- `shapes_converter`: the UML diagrams, HTML pages and SPARQL queries of ShEx schemas use the `coshamo` crate. The values of a value set and the operands of `OR` are in alphabetical order in diagrams. `ShEx2UmlError`, `ShEx2HtmlError` and `ShEx2SparqlError` have only the variants that the converters use. The function `find_annotation` is removed ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `rudof convert`: the default input format depends on the input mode. It is `turtle` for `shacl`, `csv` for `dctap` and `yaml` for `coshamo`. Before, it was always `shexc`. The default output format of a ShEx schema is `shexc`. Before, it was an error ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_converter`: `Tap2ShExConfig` has the new method `to_coshamo_converter`, and it does not have `resolve_iri`. The function `prefix_local_name` is removed ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `dctap`: `ValueConstraint::IRIStem` and `ValueConstraint::LanguageTag` contain a list of strings ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`: the conversion from SHACL to ShEx uses the `coshamo` crate. It also converts `sh:nodeKind` in property shapes ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_comparator`: the `CoShaMo` and `ValueConstraint` types are now in the `coshamo` crate. `CoShaMoConverter` returns a `Shape`, and `ShaCo::compare` compares two shapes ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_comparator`, `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`: `compare` compares the cardinalities of the properties, and shows them. A property with different cardinalities in the two shapes is in the new list `Properties with different cardinalities`. In JSON, its name is `different_cardinalities`. Before, this property was in the list of equal properties. `ValueDescription::new` takes a `Property` instead of its value constraint ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapes_comparator`, `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`: `compare` compares the value constraints of the properties, such as datatypes, node kinds and value sets. A property with different value constraints in the two shapes is in the new list `Properties with different value constraints`. In JSON, its name is `different_constraints`. Before, this property was in the list of equal properties. Use the configuration key `ignore_value_constraints` to ignore the value constraints ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: `ASTComponent::LanguageIn` and `LanguageIn` contain `LanguageRange` values. Before, they contained `Lang` values. `LanguageRange` also accepts `"*"` ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shex_ast`: `LangOrWildcard` has the new variant `AnyLang` for `@~`. `Wildcard` is now only the dot ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shacl`: the message of an `sh:hasValue` result lists the value nodes of the focus node, or says that there are none. These include the values that `sh:values` computes. The result still has no `sh:value`, as the SHACL specification defines.
- `rudof_rdf`: non-asserted triple terms have a dashed outline by default, so they differ from asserted ones in every engine. The new `line_style` key of `non_asserted_style` changes it ([#1003](https://github.com/rudof-project/rudof/issues/1003)).
- `shapes_converter`, `rudof_rdf`: `ShEx2Uml::as_html` and `VisualRDFGraph::as_html` take a `&VizConfig` argument ([#994](https://github.com/rudof-project/rudof/issues/994)).
- `shapes_converter`, `rudof_rdf`: `ShEx2Uml::as_plantuml`, `ShEx2Uml::as_image`, `VisualRDFGraph::as_plantuml` and `VisualRDFGraph::as_image` take a `&VizConfig` argument. `VizConfig::spacing` is an `Option<u32>` ([#995](https://github.com/rudof-project/rudof/issues/995)).
- README: new badges for npm and Docker, and links for the planned features ([#975](https://github.com/rudof-project/rudof/issues/975)).

### Removed
- `shapes_converter`: the direct converters `Shacl2ShEx`, `Tap2ShEx`, `ShEx2Uml`, `ShEx2Html` and `ShEx2Sparql`, and the errors `Shacl2ShExError` and `Tap2ShExError`. Convert the schema to CoShaMo first, and then convert the model. For example, use `Shacl2CoShaMo` and `CoShaMo2ShEx` of the `coshamo` crate, or `ShEx2CoShaMo` and `CoShaMo2Uml`. The configuration does not change ([#1025](https://github.com/rudof-project/rudof/issues/1025)).
- `shapemap_oxgraph`: an old crate that was not in the workspace ([#975](https://github.com/rudof-project/rudof/issues/975)).

## 0.3.42
### Fixed
- `rudof_rdf`: `is_isomorphic` gave random results for RDF 1.2 graphs with blank nodes only in triple terms; it now uses the `is_subgraph` search when the canonical forms are different.

### Changed
- CI: the GitHub Pages workflow uses `configure-pages` v6, `upload-pages-artifact` v5 and `deploy-pages` v5, because the deploy job did not find the artifact.

## 0.3.41
### Added
- `shacl`, `rudof_lib`, `rudof_cli`: SHACL validation writes the valid subgraph and the invalid subgraph with `--valid` and `--invalid`, as ShEx validation does (native engine only) ([#972](https://github.com/rudof-project/rudof/issues/972)).
- `rudof_wasm`: `validateShex` and `validateShacl` take a `subgraphs` argument, and the report then has `validTriples`, `invalidTriples`, `validSubgraph` and `invalidSubgraph` ([#972](https://github.com/rudof-project/rudof/issues/972)).
- `pyrudof`: `validate_shex` and `validate_shacl` take `subgraphs=True`, and the report then has `valid_triples`, `invalid_triples`, `serialize_valid_triples()` and `serialize_invalid_triples()` ([#972](https://github.com/rudof-project/rudof/issues/972)).

### Fixed
- `pyrudof`: the docstrings of the subgraph properties do not stop the Sphinx docs build.
- `pgschema`: the build script generates the parsers into `OUT_DIR` instead of `src/`, so the crate builds from a read-only source tree. This fixes the docs.rs builds of `pgschema` and of the crates that depend on it.
- `rudof_lib`: docs.rs builds the documentation without the `pg-db` feature, which needs a prebuilt library that docs.rs cannot download.
- `rudof_cli`: "Ouput" typo in the help of `--result-format`.
- 
### Changed
- `rudof_mcp`: no longer enables the `pg-db` feature of `rudof_lib`, which the server does not use.
- Documentation: the user manual has a new structure, for users only. Contributor and design documentation moved to `dev-docs/`, and the internals of each crate to its README. Every crate has a README with the same structure.
- `shape_path`, `shex_ast`, `shex_validation`, `rudof_lib`: ShExPath moved from `shex_ast` to the new `shape_path` crate, with no change in behaviour ([#969](https://github.com/rudof-project/rudof/issues/969)). `shape_path` does not depend on `shex_ast`, and `shex_ast::shexpath` re-exports it, so `shex_ast::shexpath::*` keeps working. `ShExJDocument::new(&Schema)` is now `shex_ast::shexpath::shexj_document(&Schema)`, and `ShExJDocument::from_value` makes a document from any ShExJ value.
- `shex_ast`: `ShExJDocument::new(&Schema)` is now `shex_ast::shexpath::shexj_document(&Schema)`, and `ShExJDocument::from_value` makes a document from any ShExJ value ([#969](https://github.com/rudof-project/rudof/issues/969)).

## 0.3.40
### Added
- `rudof_earl`: a new crate that builds [EARL 1.0](https://www.w3.org/TR/EARL10-Schema/) reports and serializes them as RDF, with the EARL, DOAP, FOAF and Dublin Core vocabularies ([#955](https://github.com/rudof-project/rudof/issues/955)).
- `shacl_testsuite`: a test-suite crate that walks the SHACL W3C manifests, extracted from `shacl`'s integration tests ([#960](https://github.com/rudof-project/rudof/issues/960)).
- `shacl_testsuite`: an `earl_report` binary that builds `rudof-shacl-earl.ttl` and `rudof-shacl12-earl.ttl`, the EARL reports submitted to `w3c/data-shapes` for the validator compliance page ([#960](https://github.com/rudof-project/rudof/issues/960)).
- `shacl`: `cargo test -p shacl --test shacl_testsuite` now discovers every approved W3C SHACL test-suite entry itself, instead of the hand-maintained test ([#966](https://github.com/rudof-project/rudof/issues/966)).
- `rudof_rdf`: added new vocab terms ([#961](https://github.com/rudof-project/rudof/issues/961)).
- `rudof_rdf`: `XsdVocab::xsd_date`, the `xsd:date` datatype IRI ([#956](https://github.com/rudof-project/rudof/issues/956)).
- `shacl`: the shape-taking node expressions (`shnex:filterShape`, `shnex:findFirst`, `shnex:matchAll`, `shnex:nodesMatching`), triple terms and `shnex:conformsToShape`, which completes SHACL 1.2 node expressions ([#868](https://github.com/rudof-project/rudof/issues/868)).
- `shacl`: the `sh:expression` and `sh:nodeByExpression` constraint components ([#868](https://github.com/rudof-project/rudof/issues/868)).
- `shacl`: a validation result reports the node its constraint comes from as `sh:sourceConstraint` ([#868](https://github.com/rudof-project/rudof/issues/868)).
- `shacl`: a `sh:targetNode` node expression other than a constant targets the nodes it outputs ([#868](https://github.com/rudof-project/rudof/issues/868)).
- `shacl`: the `sh:targetWhere` target, which targets the nodes conforming to its shape ([#868](https://github.com/rudof-project/rudof/issues/868)).
- `shacl`: The whole SHACL 1.2 core test suite is wired, with an `#[ignore]` naming the missing feature for each test that does not pass ([#868](https://github.com/rudof-project/rudof/issues/868)).
- `rudof_rdf`, `sparql_service`, `shacl`, `rudof_lib`: the `http-client` feature, which compiles oxigraph's HTTP client so that `SERVICE` in queries and SHACL-SPARQL constraints evaluated in memory reaches the endpoint it names. Native only; the `rudof` CLI, `pyrudof`, `rudof_mcp` and the Emacs bindings turn it on ([#918](https://github.com/rudof-project/rudof/issues/918)).
- `shex_ast`, `rudof_lib`, `rudof_cli`, `pyrudof`, `rudof_wasm`: [ShExPath](https://shexspec.github.io/spec/ShExPath), a path language that addresses the elements of a ShEx schema. `shex_ast` parses and evaluates paths over the ShExJ form of a schema; `Rudof::evaluate_shex_path`, the `shex-path` command, `Rudof.evaluate_shex_path` in Python and `evaluateShexPath` in JavaScript return what a path selects in the loaded schema, each element with its location as a JSON Pointer ([#958](https://github.com/rudof-project/rudof/issues/958)).
- `shex_validation`, `rudof_lib`, `rudof_cli`: ShEx validation can write the valid subgraph and the invalid subgraph ([#957](https://github.com/rudof-project/rudof/issues/957)). The valid subgraph contains the triples that the conformant node/shape pairs match, and the valid triples of the pairs that they refer to. The invalid subgraph contains the triples that the validation reads and that are not valid. Use `--valid FILE` and `--invalid FILE` in `shex-validate` and `validate`, with `--valid-format` and `--invalid-format`. In the library, use `ValidatorConfig::with_valid_sink`, `with_invalid_sink`, and the same methods of `ValidateShexBuilder`. `--statistics` also shows the number of valid and invalid triples. It does not keep these triples. A test suite in `shex_validation/tests/subgraph` checks the three subgraphs.

- `shex_validation`, `shex_ast`: ShEx validation results name the parts of the schema that fail with [ShExPaths](https://shexspec.github.io/spec/ShExPath) ([#965](https://github.com/rudof-project/rudof/issues/965)). Each line that names a triple constraint ends with `(at PATH)`, for example `(at @:Person~:age)`. If a shape has more than one triple constraint on the same predicate, the line says which one fails. A labelled triple constraint is named by its label, `$label`, and an anonymous shape by its path. In the JSON result, each error has `path`, the place where the error is, and `paths`, all the shapes and triple constraints that it names. In the library, use `ValidatorError::path`, `ValidatorError::paths`, `SchemaIR::path_of` and `SchemaIR::component_path`. `shex_ast::shexpath::SchemaPath` is the path of a shape expression or of a triple constraint.

### Fixed
- `shex_validation`: the nested lines of a ShEx validation error use the prefixes of the schema, for example `xsd:string` instead of `<http://www.w3.org/2001/XMLSchema#string>` ([#965](https://github.com/rudof-project/rudof/issues/965)).
- `rudof_lib`, `rudof_cli`: the outputs of `--visited`, `--valid` and `--invalid`, and the sinks of the library, declare the prefixes of the data ([#957](https://github.com/rudof-project/rudof/issues/957)). Thus, the Turtle output uses prefixed names. Before, it used full IRIs.
- `shex_ast`: dropped csv color format on shex validation ([#949](https://github.com/rudof-project/rudof/issues/949))
- `shacl`: serializing a shapes graph writes its node expressions back, instead of dropping them and panicking on a composite `sh:targetNode` ([#868](https://github.com/rudof-project/rudof/issues/868)).
- `shacl`: a target that cannot be resolved fails validation instead of being skipped ([#868](https://github.com/rudof-project/rudof/issues/868)).
- `shacl`, `shex`, `prefixmap`: count characters, not bytes, for string length checks ([#963](https://github.com/rudof-project/rudof/issues/963))

### Changed
- `shex_validation`: ShEx validation errors are worded for users ([#965](https://github.com/rudof-project/rudof/issues/965)). For example, `:bea does not conform to :Person: property :name: expected exactly 1 value, found 0 (at @:Person~:name)` replaces `Candidate [...] rejected: predicate :name required cardinality {1, 1} but got 0`. An error explained by one line is shown in one line. A chain of lines that repeat that a node does not conform to a shape is shown as one line. A node with no values for a shape gets the triple constraints that it misses, instead of `No candidates to match`.
- `rbe`, `shex_validation`: to name the triple constraint that fails, the match failures keep its component ([#965](https://github.com/rudof-project/rudof/issues/965)). Each entry of `MatchTableIter::failed_candidates` has the component, `RbeTable::cardinality_violations` returns the component of each violation, and `RbeTable` records the shape it belongs to (`owner`, `set_owner`). `NoMatchReason::ConditionFailed` and `NoMatchReason::CardinalityFailed` have a `constraint` field, and `ValidatorError::ClosedShapeWithRemainderPreds` has the `idx` of its shape.
- `shex_ast`, `rudof_lib`, `rudof_cli`: the `details` result of ShEx validation is a table with a one-line `Summary` column, which replaces the `Details` column ([#965](https://github.com/rudof-project/rudof/issues/965)). A result that does not fit in its row is written in full below the table, and its lines are not wrapped. To write all the details in the table, as before, use `--details-layout table` in `shex-validate` and `validate`. In the library, use `SerializeShexValidationResultsBuilder::with_shex_details_layout` with `ShExDetailsLayout::Table`. `ResultShapeMap::as_table` and `ShExOperations::serialize_shex_validation_results` take the layout as a new argument.
- `rudof_cli`: in `shex-validate`, `shacl-validate` and `validate`, `--validated-graph` is now `--visited`, and `--validated-graph-format` is now `--visited-format` ([#957](https://github.com/rudof-project/rudof/issues/957)). You can continue to use the old names.
- `shacl`: a shape cycle that closes through a node expression is rejected when the schema compiles, not during validation ([#868](https://github.com/rudof-project/rudof/issues/868)).
- `shacl`: `ShaclProcessor::before_validation` takes `&mut dyn Engine`, and `Engine::focus_nodes` is gone: a target is resolved by the shape, which an engine no longer has to implement ([#868](https://github.com/rudof-project/rudof/issues/868)).
- `rudof_rdf` no longer compiles oxigraph's HTTP client unless its `http-client` feature is on, so a crate linking `rudof_rdf`, `sparql_service`, `shacl` or `rudof_lib` makes no `SERVICE` requests and keeps the client out of every oxigraph in its build. Without the feature, `SERVICE` in a query against in-memory data is refused ([#918](https://github.com/rudof-project/rudof/issues/918)).

## 0.3.39
### Added
- `rudof_rdf`: `OxigraphEndpoint::update` sends a SPARQL Update to the endpoint's `update_url`, falling back to its query URL ([#942](https://github.com/rudof-project/rudof/issues/942)).
- `rudof_rdf_sink`: the `RdfSink` trait, with sinks that keep the triples in a graph, count them, stream them to a writer as N-Triples, N-Quads, Turtle or TriG, or send them to an endpoint through batched SPARQL Update ([#940](https://github.com/rudof-project/rudof/issues/940)).
- `rudof_rdf_sink`: `BuildRdfSink::upload_to` sends a kept graph to an endpoint ([#940](https://github.com/rudof-project/rudof/issues/940)).
- `rudof shex-validate --statistics` (and `rudof validate`) prints how many triples the validation read, and how many are distinct ([#945](https://github.com/rudof-project/rudof/issues/945)).
- `rudof shex-validate --validated-graph FILE` (and `rudof validate`) writes the triples the validation read ([#945](https://github.com/rudof-project/rudof/issues/945)).
- `shex_validation`: `ValidatorConfig::with_read_sink` takes a `TriplesSink` (`rudof_rdf_sink`) that receives every triple the validator reads; `rudof_lib`: `validate_shex().with_read_sink(..)` ([#945](https://github.com/rudof-project/rudof/issues/945)).
- `rudof shacl-validate --statistics` and `--validated-graph` (and `rudof validate`), native engine only ([#947](https://github.com/rudof-project/rudof/issues/947)).
- `shacl`: `ShaclConfig::with_read_sink`; `rudof_lib`: `validate_shacl().with_read_sink(..)` ([#947](https://github.com/rudof-project/rudof/issues/947)).
- `pyrudof`: `validate_shex(read_triples=True)`, with `triples_read`, `distinct_triples_read` and `serialize_read_triples` on the report ([#945](https://github.com/rudof-project/rudof/issues/945)).
- `pyrudof`: `validate_shacl(read_triples=True)`, with the same report fields as `validate_shex` ([#947](https://github.com/rudof-project/rudof/issues/947)).
- `rudof_wasm`: `validateShex(readTriples, readTriplesFormat)`, with `triplesRead`, `distinctTriplesRead` and `readTriples` in the report ([#945](https://github.com/rudof-project/rudof/issues/945)).
- `rudof_wasm`: `validateShacl(mode, fetchStrategy, readTriples, readTriplesFormat)`, with the same report fields as `validateShex` ([#947](https://github.com/rudof-project/rudof/issues/947)).

### Changed
- `ShExOperations::validate_shex` takes an `Option<TriplesSink>` ([#945](https://github.com/rudof-project/rudof/issues/945)).
- `shacl`: `GraphValidation` and `CachedDataValidation` read through `ReadRecorder`, which changes their `ShaclProcessor` store type ([#947](https://github.com/rudof-project/rudof/issues/947)).

## 0.3.38
### Added
- The data API reads terms in RDF 1.2 Turtle syntax: triple terms (`<<( :a :b "c" )>>`, nested too) and dir-lang strings (`"Shalom"@he--rtl`), in `add_triple`, `remove_triple`, the patterns of `triples` and node info, and so in Python and JavaScript ([#880](https://github.com/rudof-project/rudof/issues/880)).
- `rudof_rdf`: `parse_term` reads a term written as text, with `TermParseError` ([#880](https://github.com/rudof-project/rudof/issues/880)).

### Fixed
- The terms `triples` returns go back into `add_triple` and `remove_triple` unedited: IRIs come back bracketed and literals keep their lexical form ([#879](https://github.com/rudof-project/rudof/issues/879)).

### Changed
- A malformed term reports the Turtle parser's error instead of `Unexpected trailing input` ([#880](https://github.com/rudof-project/rudof/issues/880)).
- `triples` yields a `Triple`, not a `Result<Triple>`, and `Triple` derefs to the `oxrdf::Triple` of the graph ([#879](https://github.com/rudof-project/rudof/issues/879)).

## 0.3.37
### Added
- `rudof generate` reads PG-Schema as well as ShEx and SHACL, and writes a property graph (`.pg` with a type map) and its RDF encoding; all three share one intermediate representation ([#921](https://github.com/rudof-project/rudof/issues/921)).
- `rudof generate` supports closed shapes, language tags, ShEx `EXTRA`, SHACL qualified value shapes, `sh:class`, `sh:hasValue` and nodes with several PG-Schema labels ([#921](https://github.com/rudof-project/rudof/issues/921)).
- Controlled errors: `[violations]` breaks a share of the generated entities and writes the expected report, traps included, to `labels.jsonl`; `[violations.rdf]` does the same for a PG-Schema's RDF copy ([#921](https://github.com/rudof-project/rudof/issues/921)).
- Generator configuration v2, in TOML or JSON: `[run]`, `[defaults]`, `[[shape]]`, `[[property]]`, `[output]`, `[violations]` and `[targets]`. Unknown keys are errors ([#921](https://github.com/rudof-project/rudof/issues/921)).
- `[targets] coherence` searches the fill of optional properties for a graph with the coherence asked for, within `tolerance` ([#921](https://github.com/rudof-project/rudof/issues/921)).
- `rudof generate --validate` validates the generated data against its own schema, with the ShapeMap of the generated nodes ([#921](https://github.com/rudof-project/rudof/issues/921)).
- `rudof_generate` builds for WebAssembly (`load_schema_str`, `generate_in_memory`), and `rudof_wasm` exposes `generate` under the `generate` feature ([#921](https://github.com/rudof-project/rudof/issues/921)).
- `pyrudof`: PG-Schema generation, controlled errors, `set_target_coherence` and `DataGenerator.target_report`, with a demo notebook ([#921](https://github.com/rudof-project/rudof/issues/921)).
- `rudof_mcp`: the `generate_data` tool, which also loads the data for validation ([#921](https://github.com/rudof-project/rudof/issues/921)).
- `pgschema`: `PropertyGraphSchema::node_types` and `edge_types`, and `EdgeLabelPropertySpec::label_property_spec` ([#921](https://github.com/rudof-project/rudof/issues/921)).

### Fixed
- ShEx validation of a long chain or cycle of references no longer overflows the stack, and proves dependencies in a fixed order ([#921](https://github.com/rudof-project/rudof/issues/921)).
- `pgschema` reads negative integers in `.pg` data ([#921](https://github.com/rudof-project/rudof/issues/921)).
- `rudof generate` keeps SHACL and ShEx value sets, and a shape's required properties under `max_properties` ([#921](https://github.com/rudof-project/rudof/issues/921)).

### Changed
- `rudof generate -r` has no default: the configuration's format applies, Turtle by default ([#921](https://github.com/rudof-project/rudof/issues/921)).
- `[output]` takes a folder, `dir`, and the `formats` to write; the files in it have fixed names ([#921](https://github.com/rudof-project/rudof/issues/921)).
- `fill` also applies to optional shape references; required ones are always generated ([#921](https://github.com/rudof-project/rudof/issues/921)).

### Removed
- Generator configuration v1: a configuration needs `version = 2` ([#921](https://github.com/rudof-project/rudof/issues/921)).
- The `labels` options of `[violations]` and `[violations.rdf]`, now fixed file names, and `ignore_min_cardinality` ([#921](https://github.com/rudof-project/rudof/issues/921)).
- `pyrudof`: `GeneratorConfig.to_toml_file` ([#921](https://github.com/rudof-project/rudof/issues/921)).

## 0.3.36
### Added
- `rudof compare` compares RDF data as well as schemas, with `--data1` and `--data2`: `isomorphic`, `equivalent`, `subgraph`/`supergraph` or `different`, up to blank node renaming. RDF 1.2 triple terms included ([#925](https://github.com/rudof-project/rudof/issues/925)).
- `--subgraph-mode` sets how blank nodes are mapped: `injective` (default), `homomorphic` or `entailment`.
- `--show-diff` lists the triples each graph is missing and how their blank nodes were matched, searching at most `--exact-search-limit` steps (default 100000) before the diff is marked approximate.
- `rudof_rdf`: `is_isomorphic`, `is_subgraph_with`, `compare_graphs_with` and `diff_graphs`, with `GraphRelation`, `SubgraphMode` and `GraphDiff`; `show_term` and `show_triple` write terms with prefixed names.
- `rudof_lib`: `Rudof::compare_data` and `compare_loaded_data`, whose builder runs with `execute()` or `execute_diff()`.
- `pyrudof`: `compare_data`, `compare_loaded_data`, `diff_data` and `diff_loaded_data`.
- `rudof_wasm`: `compareData`, `compareLoadedData`, `diffData` and `diffLoadedData`.
- `rudof_rdf`: `ParseBudget` bounds SHACL path parsing, shared between parsers through `ShaclPathParser::with_budget`.
- `rudof_rdf`: `parse_path`, `MAX_PATH_DEPTH`, `MIN_PARSE_STEPS` and `PARSE_STEPS_PER_TRIPLE` are public.
- `rudof_rdf`: `ParseBudget::take_free_members` and `FREE_LIST_MEMBERS` give the lists of a shapes graph 65,536 free members.
- `shacl`: `max_results`, unset by default, fails validation once one shape holds more results and evidences than it allows; an `Engine` keeps it in its `Retention`.

### Fixed
- A cyclic SHACL path is an invalid path error instead of a stack overflow.
- A SHACL path nested more than 64 levels, or one shared through a blank node past the parse budget, is an invalid path error instead of a stack overflow or an exponential expansion.
- An invalid part of a SHACL path is reported with its own error instead of `Unsupported SHACL path construct`.
- Long RDF lists (`sh:in`, `sh:or`, sequence paths) are parsed in linear time, without a stack overflow.
- `sh:inversePath` over a path that is not a single predicate is evaluated instead of panicking ([#920](https://github.com/rudof-project/rudof/issues/920)).
- Long sequence paths are evaluated in linear time, without a stack overflow.
- Nested repetition paths, such as `((:p*)*)*`, are evaluated in polynomial time.
- Literals typed `xsd:long`, `xsd:short`, `xsd:byte` and the other integer types keep their lexical form, so `sh:hasValue`, `sh:in` and ShEx value sets match `"01"^^xsd:long`.
- A range constraint that mixes those types with `xsd:integer` compares the values instead of failing.
- Deeply nested or long chains of SHACL shapes, and recursive shapes over long data chains, are compiled and validated instead of overflowing the stack.
- A long chain of `owl:imports` under `sh:prefixes` is followed without a stack overflow.
- Reading a validation report keeps one level of `sh:detail`, so a cyclic or deep `sh:detail` no longer overflows the stack.
- A node expression that is cyclic, nests more than 64 levels or exceeds the parse budget is a parse error instead of a stack overflow.
- `shnex:filterShape`, `shnex:findFirst`, `shnex:matchAll` and triple term node expressions are parse errors instead of panics.
- `shnex:nodesMatching` runs once per validated shape instead of once per focus node, and a shape deactivated through its own `shnex:nodesMatching` is an error instead of endless recursion.
- Evaluating a node expression for one focus node fails after 1,000,000 steps, as nested `shnex:flatMap` can fan out exponentially.
- Ill-formed terms in `sh:targetNode`, `sh:languageIn`, `sh:hasValue`, `sh:in` and `sh:disjoint` are skipped or reported instead of panicking, and are written back as they were read.
- A recursive shape over a data cycle whose node has several values, or whose triple has several reifiers, is validated instead of recursing without end: each node is cut when it is reached again.
- An error inside `sh:not`, `sh:and`, `sh:xone`, `sh:qualifiedValueShape` or a `sh:qualifiedValueShapesDisjoint` sibling fails validation instead of counting as non-conformance.
- An error while following a property shape's SHACL path, such as an endpoint that cannot be reached, fails validation instead of leaving the focus node unchecked.
- Parsing a shapes graph charges the parse budget for list members and blank node expression triples, so a list shared by many shapes is a parse error instead of taking quadratic memory (1.9 GB for 27 KB of Turtle).
- A cycle through the sibling shapes of `sh:qualifiedValueShapesDisjoint` is rejected as a negative cycle, as `sh:not` is; it used to be missed.
- A cycle through `sh:xone`, or a `sh:qualifiedValueShape` with `sh:qualifiedMaxCount`, is rejected as a negative cycle; LFP and GFP used to take it as positive and cut it the wrong way round.
- A cycle through `sh:not`, such as `:S sh:not :S` or `:S sh:not :T . :T sh:node :S`, is rejected as a negative cycle, and the error names the self-referring shape. A cycle negated only from outside is still accepted.
- A cycle through `sh:reifierShape` is rejected, as the dependency graph now has its edge.
- A shape with `sh:ignoredProperties` keeps its `sh:hasValue`, `sh:in`, SPARQL constraints and `sh:deactivated`.
- On native targets, a debug build no longer crashes on input at the 64-level depth limit: parsing, compiling, validating, report reading, RDF writing, `ByShape` prefetching and `sh:pattern` compilation share one stack check.
- A `sh:deactivated` node expression that does not read the focus node is evaluated once per shape instead of once per focus node: 10,000 focus nodes take 0.1 s instead of 28 s.
- With `store_evidences` off, the default, validation drops evidence as it is made instead of keeping copies the report left out: 100,000 conforming focus nodes take 165 MB instead of 870 MB.

### Changed
- `rudof compare` no longer requires `--schema2`, since data mode uses `--data1` and `--data2`.
- A SHACL `sh:detail` result has no details of its own, so reports stay small for long chains.
- The shapes in a `Dependency graph has cycles` error can be listed in another order, as cycles are now found without recursion.
- A shapes graph whose cycle passes through `sh:qualifiedValueShapesDisjoint` siblings, `sh:xone`, a `sh:qualifiedMaxCount` qualified shape, `sh:not` or a negated `sh:reifierShape` is rejected as non-stratified under LFP and GFP, where it used to compile. A cycle through `sh:qualifiedMinCount` alone still compiles.
- A value of `sh:ignoredProperties` that is not a list is a parse error, and several values ignore the members of all of them instead of one picked at random.
- `Engine` has a new required method, `node_expr_state`.
- SHACL parsing and validation have hard limits, each reported as an error: 64 nesting levels for a path or node expression, 4096 parse steps plus 16 per triple, and 1,000,000 node expression steps per focus node.
- `RDFRegex::new`, and so `sh:pattern`, accepts a regular expression nested at most 64 levels instead of the regex crate's 250, as a deeper one overflowed the stack of a debug build.

### Removed

## 0.3.35
### Added
### Fixed
- Avoid showing internals in error messages, issue #914
- Improved ShExR-ShExJ-ShExC round-trip
- Stack overflow when a shape refers to itself solving issue #916

### Changed
### Removed

## 0.3.34
### Added
- `show_shex` takes `show_statistics` and `show_dependencies`, each reported on its own ([#909](https://github.com/rudof-project/rudof/issues/909)).
- `rudof_lib::types` re-exports `Object` and `IriOrBlankNode`, and adds `Bindings`, the SELECT solutions with every term qualified as an `Object` ([#909](https://github.com/rudof-project/rudof/issues/909)).
- `ResultShapeMap::iter_sorted` walks the entries in the order `as_table` and `as_csv` write them.
- The RDF term types, the SHACL validation results and the ShEx validation statuses carry a JSON Schema.
### Fixed
- `execute_sparql_query` advertised DESCRIBE, which it rejects ([#909](https://github.com/rudof-project/rudof/issues/909)).
- `rudof://current-data/turtle` was advertised but not served ([#909](https://github.com/rudof-project/rudof/issues/909)).
- `export_image` reported a missing PlantUML installation as a protocol error ([#909](https://github.com/rudof-project/rudof/issues/909)).
- `node_info` accepted a depth of 0, which returns nothing ([#909](https://github.com/rudof-project/rudof/issues/909)).
- `check_shex` discarded the well-formedness answer and reported the explanation as the result ([#909](https://github.com/rudof-project/rudof/issues/909)).
### Changed
- Every MCP tool parameter with a fixed set of values declares them in its input schema ([#909](https://github.com/rudof-project/rudof/issues/909)).
- `validate_shacl`, `validate_shex`, `execute_sparql_query` and `node_info` report the facts as structured content with typed RDF terms, and `content` carries a short summary instead of the whole report ([#909](https://github.com/rudof-project/rudof/issues/909)).
- `node_info` sources its arcs from `node_neighborhood`, so their depth starts at 1 and literals keep their datatype and language tag ([#909](https://github.com/rudof-project/rudof/issues/909)).
- `validate_shex` accepts ShExR schemas, like `show_shex` and `check_shex` ([#909](https://github.com/rudof-project/rudof/issues/909)).
- A ShEx schema that is not well-formed is `check_shex`'s answer, not a tool error ([#909](https://github.com/rudof-project/rudof/issues/909)).
### Removed
- The `rudof://formats/*` resources, now that the tool schemas carry the accepted values ([#909](https://github.com/rudof-project/rudof/issues/909)).
- `shapemap_format` from `validate_shex`: only `compact` was ever accepted ([#909](https://github.com/rudof-project/rudof/issues/909)).
- The `change_directory` tool, and with it the per-session working directory: a relative path resolves against the directory the client started the server in ([#903](https://github.com/rudof-project/rudof/issues/903)).

## 0.3.32
### Fixed
- SHACL `sh:targetClass`, implicit class targets and `sh:class` did not follow `rdfs:subClassOf` at all depths, so instances of a sub-subclass were missed. The W3C tests only use one level.
- The MCP server announced itself as `rmcp` instead of `rudof_mcp` ([#901](https://github.com/rudof-project/rudof/issues/901)).
- The MCP server rejected over `streamable-http` protocol versions it accepts over stdio, such as `2026-07-28` ([#901](https://github.com/rudof-project/rudof/issues/901)).
- `execute_sparql_query` with `query_natural_language` asked for sampling from clients that do not support it ([#901](https://github.com/rudof-project/rudof/issues/901)).
### Changed
- MCP `--allowed-network` (CIDR ranges) is replaced by `--allowed-origin` (RFC 6454 origins) and the new `--allowed-host`, required when binding to `0.0.0.0` or `::` ([#901](https://github.com/rudof-project/rudof/issues/901)). `McpConfig` swaps `allowed_networks` for `allowed_origins` and `allowed_hosts`. See [Allowed origins and hosts](docs/src/cli_usage/mcp.md#allowed-origins-and-hosts).
- Terminating an MCP session with `HTTP DELETE` answers `202`, not `204`, and `202` for an unknown session id, not `404` ([#901](https://github.com/rudof-project/rudof/issues/901)).
- `tools/list`, `prompts/list` and `resources/list` drop cursor pagination ([#901](https://github.com/rudof-project/rudof/issues/901)).

## 0.3.31
### Added
- `readShexAsync` in the WebAssembly `endpoints` build: reads a ShEx schema and fetches the schemas it imports with `IMPORT <iri>`.
### Fixed
- ShEx `IMPORT` did not work in WebAssembly. It works now with `readShexAsync`; the synchronous `readShex` still cannot do it, but the error says why.

## 0.3.30
### Added
- `shacl-validate --fetch-strategy by-shape` validates data from a SPARQL endpoint with far fewer queries, fetching it shape by shape. See [Validating against a SPARQL endpoint](docs/src/cli_usage/shacl_validate.md#validating-against-a-sparql-endpoint).
### Fixed
- SHACL validation against a SPARQL endpoint asked for every triple first, which fails on a large endpoint such as Wikidata. The class index is now built only for data in memory.

## 0.3.29
### Added
- The minimum interval between two requests to a SPARQL endpoint is configurable, per endpoint and as a default ([#899](https://github.com/rudof-project/rudof/issues/899)). See [Request rate limiting](docs/src/references/config.md#request-rate-limiting).
- ShEx validation of a shapemap against a SPARQL endpoint prefetches the arcs of its nodes: 100 nodes take 5 requests instead of 100 ([#899](https://github.com/rudof-project/rudof/issues/899)).
- `Rudof::endpoint_request_count`, `endpoint_request_count()` in Python and `requestCount()` in WebAssembly report the requests sent to the endpoint in use ([#899](https://github.com/rudof-project/rudof/issues/899)).
### Changed
- Endpoints on a loopback host, including the local QLever container, no longer wait between requests by default ([#899](https://github.com/rudof-project/rudof/issues/899)).

## 0.3.28
### Changed
- The SHACL recursion semantics are renamed after the fixed point they compute: `cautious` is now `lfp` and `brave` is now `gfp`. The old names are still accepted as aliases.
- A SHACL validation result for `sh:node`, `sh:and`, `sh:or` or `sh:xone` now carries the nested results that caused it as `sh:detail` ([#897](https://github.com/rudof-project/rudof/issues/897)). See [Which shape caused a violation](docs/src/cli_usage/shacl_validate.md#which-shape-caused-a-violation).

## 0.3.27
### Added
- The `@rudof/rudof` npm package also ships a build with remote SPARQL endpoints, in `endpoints/`: `import "@rudof/rudof/endpoints"` (or `@rudof/rudof/endpoints/web`, `@rudof/rudof/endpoints/node`) loads it in runtimes with JSPI, while the main build is unchanged. `bindings/wasm/build.sh` builds it in `pkg/endpoints/`.
### Fixed
- The base direction of a directional language-tagged string was dropped on the way into the abstract term model ([#875](https://github.com/rudof-project/rudof/issues/875)), so everything reading the loaded data through it (`triples`, `node_neighborhood`, `rudof node`) reported `"Shalom"@he--rtl` as `"Shalom"@he`: a term that is not in the data. The data itself was always faithful, as the store, `load_data` and `serialize_data` all keep the direction. [RDF 1.2](https://www.w3.org/TR/rdf12-concepts/#section-Graph-Literal) makes the base direction a component of the literal, so `ConcreteLiteral::StringLiteral` now holds one, `datatype()` returns `rdf:dirLangString` for it, and the two terms stop comparing and hashing as equal.

## 0.3.26
### Added
- Staging of the loaded RDF data ([#865](https://github.com/rudof-project/rudof/issues/865)): `begin_staging`, `commit_staging`, `rollback_staging`, `staging_depth` and the `staging()` guard, which rolls its frame back when dropped. Only the data is staged; a rollback also clears the validation results, the query results and the loaded query. In Python as `with rudof.staging():`, in JavaScript as `beginStaging`/`commitStaging`/`rollbackStaging`/`stagingDepth`.
- `add_triples` and `remove_triples`, applying a batch of triples in one operation: nothing is written unless every triple parses. Also in Python and as `addTriples`/`removeTriples` in JavaScript.
- Partial support for SHACL 1.2 node expressions ([#868](https://github.com/rudof-project/rudof/issues/868), [SHACL 1.2 Node Expressions](https://www.w3.org/TR/shacl12-node-expr/)), which map a focus node to a sequence of nodes.
- Now `sh:deactivated` and `sh:targetNode` are node expressions, as SHACL 1.2 defines them.
- W3C SHACL 1.2 test suite for Node Expressions
- Remote SPARQL endpoints in the WebAssembly bindings ([#887](https://github.com/rudof-project/rudof/issues/887)), with the new `endpoints` feature of `rudof_wasm`: `useEndpoint` selects an endpoint as the data, and `validateShexAsync`, `validateShaclAsync`, `runQueryAsync` and `nodeInfoAsync` validate, query and inspect it, returning a `Promise`. The validators stay synchronous: while waiting for an HTTP response (made with `fetch`, replaceable with `setFetch`), the WebAssembly stack is suspended with JSPI (JavaScript Promise Integration), so the event loop keeps running. A module built with the feature needs a runtime with JSPI (e.g. Chrome 137+, Node.js 25+), so the feature is off by default and the default build is unchanged. In `rudof_rdf`, `sparql_service` and `rudof_lib`, the `jspi` feature makes `OxigraphEndpoint` and the endpoints of `RdfData` available on wasm, with the native client's caching, rate limiting and retries.
### Fixed
- The Turtle, TriG and N3 parsers were built as lenient whatever the reader mode was ([#878](https://github.com/rudof-project/rudof/issues/878)), so `--reader-mode strict` validated none of what the parser itself checks and ill-formed terms reached the graph: a literal with no language tag whose datatype is `rdf:langString`, a language tag that is not well-formed BCP 47, or an IRI that is not valid once resolved against the base. Strict mode, the default, now validates every term and stops at the first error. Lax mode stays lenient: it is best effort, so an ill-formed term is still read as it is written.
- A term given as text was neither resolved against a base IRI nor checked to be an absolute IRI ([#877](https://github.com/rudof-project/rudof/issues/877)), so `add_triple("<alice>", ":b", ":c")` stored the relative IRI `alice` (in the subject, the predicate, the object or the datatype of a literal) and serializing the data wrote out what is not valid RDF on its own. A relative IRI is now resolved against the session's base IRI, the one `load_data` already resolves the documents it reads against (`base_iri` in the configuration, or the current directory), and an IRI that cannot be made absolute is an error instead of reaching the graph. This covers `add_triple`, `remove_triple`, `triples` and their batch forms, and the node and predicates of `rudof node` / `node_neighborhood`.
- A node, a term, a shape label or a predicate given as text was truncated to the part the parser understood, and the rest of the input dropped ([#874](https://github.com/rudof-project/rudof/issues/874)): `rudof node -n 'ex:alice basura'` inspected `ex:alice`, `add_triple` stored a term nobody asked for, `remove_triple` reported success and removed nothing (or the wrong triple), `triples` answered a different query, and `"Hola"@es--rtl` became `"Hola"@es`. Input that is not fully used is now a parse error naming the text that could not be used, as a whole shapemap already was. Whitespace and comments around the term are still accepted.
- Fixed nix package build
- Pinned gcc/libstdc++ to avoid `lbug` crate build issues
- `NeighsRDF::shacl_instances_of` returned only the direct `rdf:type` instances of a class instead of its SHACL instances (`rdf:type/rdfs:subClassOf*`), so the instances of a subclass were missed by `sh:targetClass`, by implicit class targets and by `shnex:instancesOf`.
- `ConcreteLiteral::numeric_value` returned `None` for a number written as a datatype literal (`"23"^^xsd:integer`), now are processed as expected.
### Changed
- `shacl::types::Target` is now generic, as `sh:targetNode` holds a node expression: `ASTTarget` in the AST, `IRTarget` in the IR.
- The SHACL test harness parses each kind of manifest (`sht:Validate`, `sht:EvalNodeExpr`) with its own entry type and runner, and the test cases of a directory are declared with the new `suite_tests!` macro instead of one handwritten function each.
- `OxigraphEndpoint` makes its HTTP requests through a small platform layer (`reqwest` and tokio natively, `fetch` and JSPI on wasm). A request answered with an error status now fails with `OxigraphEndpointError::HTTPStatusError`, which carries the start of the response body (e.g. the endpoint's explanation of a SPARQL syntax error), instead of `HTTPRequestError`.

## 0.3.25
### Added
- `add_triple`, `remove_triple` and `triples` in `rudof_lib`'s `DataOperations`, so the loaded RDF data can be changed and walked triple by triple instead of only serialized whole. Terms are written as text (`ex:alice`, `_:b1`, `"23"^^xsd:integer`), `triples` takes a pattern whose unset positions match any term, and only the in-memory graph can be modified (a SPARQL endpoint and QLever are read-only). Also in the Python bindings, with the new `Triple` and `TripleIterator`, and in JavaScript as `addTriple`/`removeTriple`/`triples`.
- `shacl`: `sh:subsetOf` ([SHACL 1.2 §SubsetOfConstraintComponent](https://www.w3.org/TR/shacl12-core/#SubsetOfConstraintComponent)). The W3C SHACL 1.2 test suite is now part of the test run, starting with its two approved `sh:subsetOf` tests.
- Nix: a dev shell, the rudof packages, NixOS and home-manager modules, a generated options reference, and a CI pipeline building them.
- Shell completion scripts are now produced by a dedicated binary and generated in CI, replacing the `completion` command.
- The configuration lookup now also searches the system config directory.
### Fixed
- SPARQL queries over in-memory RDF data were answered from a store built before the data last changed, so `load_data` merging more data in was invisible to them. Every mutation of the graph now drops that store, which the next query rebuilds.
- A literal whose datatype contains `://` (`"23"^^<http://www.w3.org/2001/XMLSchema#integer>`) was taken for a bare IRI by the lax IRI normalization, wrapped in angle brackets and then failed to parse as a node selector. A leading quote now keeps a term out of that normalization.
- SHACL shapes with a composite property path (`sh:path ( ex:a ex:b )`, `sh:alternativePath`, `sh:inversePath`, `sh:zeroOrMorePath`, `sh:oneOrMorePath`, `sh:zeroOrOnePath`) panicked when the shapes graph was serialized back to RDF, as `rudof shacl -s FILE -r turtle` does. Paths are now written as the blank node structures and RDF collections SHACL defines for them, through the new `BuildRDF::add_shacl_path` and `BuildRDF::add_rdf_list`.
- Serializing SHACL shapes wrote `sh:nodeKind` with the `sh:datatype` predicate, and panicked for every node kind other than `sh:IRI`. The six kinds are now written with `sh:nodeKind`.
- ShExC: chained facets and facets written in mixed case were not parsed (#857).
### Removed
- `completion` command, superseded by the generated completion scripts.

## 0.3.24
### Added
- Online demo: diagrams are drawn in the browser with PlantUML compiled to JavaScript with TeaVM (`@plantuml/core`, loaded on first use): RDF data as a graph, ShEx schemas (and SHACL shapes, through ShEx) as UML class diagrams, with their source and an SVG download. ShEx schemas can be converted to ShExC, ShExJ, ShExR and SPARQL, and read from ShExR; SHACL shapes to any RDF format and to ShEx.
### Fixed
- ShExR: the blank nodes of triple expressions were read as their labels, so ShExC written from a ShExR schema had `$_:b3`-style labels on every triple expression. Only IRIs are labels now.
- SHACL to ShEx conversion (`convert -m shacl -x shex`) panicked on most shapes, because most constraint components were unimplemented. `sh:minCount`/`sh:maxCount` are now the cardinality of the triple constraint, `sh:node` a reference to the shape, several components are combined with AND, and what can't be converted yet fails with an error naming it.
- ShEx schemas in `json` or `jsonld` are read as ShExJ (which is JSON-LD); reading them, or a format that can only be written (`plantuml`, `svg`, ...), panicked.
- ShEx to SPARQL conversion wrote the base IRI as a bare line instead of `BASE <...>`, and SHACL to ShEx conversion printed the generated schema to standard output.

## 0.3.23
### Added
- Property graph data is serialized in YARS-PG (the syntax it is read from), sorted by name so the output is stable, or as JSON (nodes and edges with their labels and properties). Before, every format printed a debug dump of the graph. `pgschema`'s `PropertyGraph` has the new `to_yarspg()` and `to_json()`.
- Online demo: reorganized in three sections with their own tabs: Data (RDF, and property graphs in YARS-PG), Validate (ShEx, SHACL, PGSchema) and Query (SPARQL: `SELECT` results as a table, `ASK`, and the graph of `CONSTRUCT` and `DESCRIBE`, with example queries). Links name the section and the tab (`#validate/shacl`); the earlier ones still work.
- Online demo: an RDF tab converts RDF data between Turtle, N-Triples, RDF/XML, JSON-LD, TriG, N3, N-Quads and PlantUML, with buttons to copy the result or use it as the next input.
- Online demo: a PGSchema tab validates a property graph (YARS-PG) with a PGSchema and a type map, and shows the result as a table of nodes and edges or in the compact, JSON and CSV formats.
### Fixed
- SPARQL `DESCRIBE` queries panicked, which on wasm aborts the module. They now run like `CONSTRUCT` queries and return the description of the resources as a graph.
- Reading RDF data in TriG or N3 panicked, which on wasm aborts the module. Both are now parsed: the triples of TriG named graphs are merged into the graph (as with N-Quads), and N3 that can't be represented in RDF is an error in strict mode and skipped in lax mode.
- YARS-PG: escaped quotes (`\"`) in string values were kept with the backslash; they are now read as `"`.
- Serializing property graph schema validation results in the `details` format panicked, which on wasm aborts the module. It now fails with an error saying the format is not implemented yet.

## 0.3.22
### Added
- WebAssembly: ShEx and SHACL validation now work on `wasm32-unknown-unknown`. The new `rudof_wasm` crate (`bindings/wasm`) provides JavaScript bindings via `wasm-bindgen`, built on `rudof_lib` and mirroring the Python bindings: a `Rudof` class keeps a session (`readData`, `readShex`, `validateShex`, `readShacl`, `validateShacl`, `runQuery`, `convertSchemas`, `validatePgschema`, ...), reports are plain objects, and errors are thrown with their category (`ShExError`, `DataError`, ...) as name. TypeScript declarations are generated and the tests run on wasm in CI. The optional subsystems of `rudof_lib` (`comparison`, `conversion`, `dctap`, `pgschema`, `rdf-config`, `pg-db`) are now Cargo features, enabled by default, which the bindings can leave out: with the new `wasm-release` profile the `.wasm` is 9.5 MB with every feature (14.6 MB before) and 7.4 MB without them. SHACL's SPARQL engine and `sh:sparql` constraints run on Oxigraph's embedded store. Features that need a filesystem, network access or native tools are not available on wasm and fail with an error saying so; a base IRI must be given explicitly (for example with `base_iri` in the configuration).
- npm package: the JavaScript bindings are published to npm as [`@rudof/rudof`](https://www.npmjs.com/package/@rudof/rudof) (the name `rudof` is refused by npm as too similar to an existing package) when a GitHub release is published (`.github/workflows/npm.yml`; release candidates get the `next` tag). One package serves Node.js (`require`/`import`) and browsers and bundlers (`await init()` first), with TypeScript declarations; `bindings/wasm/build.sh` assembles it in `bindings/wasm/pkg` and runs `wasm-opt` when installed, which shrinks the `.wasm` from 9.5 MB to 6.0 MB (2.2 MB gzipped).
- Online demo in the manual (`docs/src/demo`, linked from the new "Online demo" page): validates RDF data with ShEx (data, schema and shape map) or SHACL (data and shapes graph) in the browser, using the `@rudof/rudof` npm package from jsDelivr.
- `shacl`: the `sh:message` of a SPARQL-based constraint (`sh:sparql`) can now contain `{?varName}` and `{$varName}` blocks ([SHACL 1.0 §5.3.2](https://www.w3.org/TR/shacl/#results-message), [SHACL 1.2](https://www.w3.org/TR/shacl12-sparql/#sparql-constraints-variables)). The validator replaces each block with the value of that SELECT result variable in `sh:resultMessage`; a variable with no value leaves the block unchanged. The new generic `shacl::types::interpolate_message`, `shacl::types::object_to_message_value` and `MessageMap::interpolate` take a resolver function, so other result message sources can use them too.
- `node_neighborhood` iterator and `NeighsIterator`, to walk a node's arcs lazily.
### Fixed
- ShExJ: numeric values (`xsd:integer`, `xsd:decimal`, `xsd:double`) in value sets and annotations now keep their lexical form, as the ShExC parser and the RDF data already did. Before, a numeric value set from a ShExJ schema did not match numeric values in the data and the ShExJ to ShExC round trip failed for these values; the compact printer now writes them as bare numbers (for example `[ 0 ]`). 13 more entries of the shexTest suite pass.
- Serializing ShEx validation results as RDF (`turtle`, `ntriples`, ...) and SHACL validation results as `json` panicked, which on wasm aborts the module until the page is reloaded. They now fail with an error saying the format is not implemented yet.
- On wasm, SHACL validation result tables (`compact`, `details`) and property graph schema validation results in CSV no longer contain terminal colors and hyperlinks (ANSI escape codes), which showed up as stray characters in web pages. The new `rudof_lib::utils::terminal_colors()` is false on wasm; native builds keep their colors.
- RDF 1.2 triple terms are handled in ShEx validation.
- SHACL property path results kept literal endpoints.
- Python bindings: panics are catchable, `QueryResults` is coherent, and arcs are bounded.
- `prefixmap`: IRI qualification colorization is now deterministic.
- `rudof_lib`: the ShEx source IRI is built from the path instead of from its file name.
- Nix: the package and the dev shell build properly.
### Changed
- The Python bindings were refactored.

## 0.3.21
### Added
- `shex --compiled-schema <FILE>`: loads a precompiled `SchemaIR` cache produced by `--compile-to` (previously only `shex-validate` could load one), to inspect it without the original schema source. Only `-r internal` (plus `--statistics`/`--show-dependencies`) can be used with it — other result formats need the parsed schema (AST), which the cache doesn't preserve, and now fail with an error explaining that. See the [precompiled ShEx schemas guide](docs/src/using-rudof/precompiled-shex-schemas.md).
- New `ShExFormat`/`--format`/`--schema-format`/`--result-format` value `binary`, unifying the precompiled-cache flags with `shex`'s and `shex-validate`'s regular `-s`/`-f`/`-r`/`-o` vocabulary: `shex -s schema.shex -r binary -o schema.bin` compiles and writes a cache exactly like `--compile-to`, and `-f binary -s schema.bin` loads one back exactly like `--compiled-schema`. The dedicated flags are unchanged and are now thin shortcuts over the same `ShExFormat::Binary` handling.
- `rudof_mcp`: two new tools. `get_rudof_version` reports the rudof version the MCP server is running (matching `rudof --version`). `manage_prefixes` brings the shell's `prefixes` command to MCP sessions — with no `action` (or `action: "list"`) it shows the session's current default prefixes, and `action: "add"/"remove"/"rename"/"copy"` manage them, always returning the full updated list.
- `shex -r binary -o FILE` (and `--compile-to FILE`) now prints "`N` shape(s) saved in `FILE`" to stderr, so compiling a schema to a cache no longer produces silent output. Kept off stdout deliberately: for `-r binary` that stream carries the binary cache payload itself.
### Fixed
- `convert -m dctap -x shex`: a DCTAP row with exactly one `valueDataType` (the common case) got a bare triple constraint (`<pred> .`) instead of `<pred> xsd:sometype` — `parse_node_constraint` built the `NodeConstraint` but never wrote it back into the shape expression. Rows with zero or two-or-more `valueDataType` values were unaffected.
- `shex --no-show-schema`: silently had no effect, because clap's `SetFalse` action gave the field an implicit default of `true` and the command code never read it. It is now `SetTrue` with an explicit `default_value_t = false`, so whichever of `--show-schema`/`--no-show-schema` comes last wins. This matters for `-f binary`, where `--no-show-schema` is the way to load a precompiled schema without hitting the unavailable `shexc` result format.
- `shex`/`shex-validate`: `-r internal` (and `--statistics`/`--show-dependencies`) unconditionally required the parsed schema (AST) even though they only read the compiled `SchemaIR`, so a precompiled schema always failed with "No ShEx schema loaded" for those formats too. The AST is now fetched lazily, only for the formats that need it.

## 0.3.20
### Added
- `rudof_mcp`: two new tools bringing the shell's `reset`/`cd` commands to MCP sessions. `reset_session_state` clears session state (all, or specific targets — data, shex, shacl, shapemap, ...), mirroring the shell's `reset` and `rudof_lib::Rudof::reset_*`. `change_directory` gets/sets the session's *virtual* working directory used to resolve relative local file paths passed to other tools — deliberately not `std::env::set_current_dir` like the shell's `cd`, since under the streamable-HTTP transport several sessions run concurrently in one OS process and share its real cwd.
- `shacl`'s `--result-shapes-format`/`--shapes-format` now accept `json` as an alias for `jsonld`, matching `data`'s `--result-format`.
- `rudof_generate`: the generated data now satisfies the schema it came from — entities are typed with the class their shape targets, a target class is derived from a ShEx `rdf:type` value set, `--seed` actually determines the graph, properties constrained to an IRI get a value, an undeclared minimum cardinality is treated as optional, the count for an unbounded cardinality is configurable, and the crate version is reported instead of a hardcoded `0.1.0`.
### Fixed
- `query -e <endpoint>` against SPARQL endpoints that append non-standard top-level fields to their JSON results (e.g. QLever's `"meta":{...}`) failed with "Unexpected JSON after the end of the bindings array", since the strict `sparesults` reader only tolerates `head`/`results`/`boolean` at the top level. The response body is now sanitized before parsing, so such endpoints (e.g. `wikidata_qlever`) work like any other.
- `shacl -r jsonld`/`-r json` now honors `rdf.pretty_json`/`rdf.colorize_json` the same way `data`/`shell` already do, so SHACL JSON-LD output is indented by default.
- `convert -x html`: `-t`/`--target-folder` was parsed but silently ignored (the code read `-o` instead), so HTML conversion always failed with "Output folder must be specified for HTML conversion" even when `-t` was given.
- `shacl-validate --with-evidences`: a `sh:reifierShape` violation could be silently dropped while bucketing evidence per focus node, wrongly showing the outer node as "Conforms". Nested property-shape and reifier-shape outcomes are now attributed to the node they were computed on behalf of.
### Changed
- `--predicates` now accepts a comma-separated list of predicates.
- `mcp`'s `--allowed-network` now also accepts a comma-separated list, in addition to repeating the flag.

## 0.3.19
### Added
- `BuildRDF::serialize_with_blank_node_mode`: serializes a graph with explicit control over blank node identifiers via the new `BlankNodeMode` enum — `Simplify` (default) rewrites blank nodes to short sequential ids (`_:b0`, `_:b1`, ...) in the order they're first encountered, `Preserve` keeps the original identifiers. `BuildRDF::serialize` now delegates to it with `BlankNodeMode::default()`, so existing output is unchanged (#797)
- `RdfDataConfig` gains `pretty_json` (default `true`) and `colorize_json` (default `false`): `data`/`shell` output in `json`/`jsonld` result format is now indented by default instead of single-line compact JSON; `colorize_json` additionally styles it with ANSI colors (only when `pretty_json` is on, and only on a real terminal). Set `rdf.pretty_json = false` to restore the old compact output. Settable in the shell via `config set rdf.pretty_json false` / `config set rdf.colorize_json true`, or in `rudof.toml` under `[rdf]`
- `rudof shell`: new built-in `cd [DIR]` command. With no argument, prints the shell's current working directory; with `DIR`, changes it via `std::env::set_current_dir`. Unlike `!cd DIR`, which only affects the one-off subshell spawned to run it, this changes the actual process cwd, so later relative paths (`data FILE`, `!ls`, ...) resolve against it for the rest of the session
- `--qlever-index-dir <DIR>`: new CLI flag (any command that accepts `--backend`) to pin the QLever on-disk index to a specific directory, overriding `[rdf.qlever] index_dir` without needing a TOML config file. Lets a user share a built index between rudof sessions/machines by pointing them at the same directory — the (idempotent) index-build step is skipped whenever it's already there. The resolved index directory (explicit or auto-fingerprinted under the platform cache dir) is now also logged at startup so it's always visible (#804)
### Fixed
### Changed
### Removed

## 0.3.18
### Fixed

Fix release/artifact builds broken by the lbug dependency

lbug (LadybugDB) imposes platform floors that broke both artifact jobs:

- Linux: it only ships glibc prebuilt static libs and needs C++20
  <format>, unavailable in the musl-cross-make toolchains. Build
  Dockerfile_rudof against x86_64-unknown-linux-gnu instead of musl,
  and ship a slim ubuntu:26.04 runtime image (matching the builder's
  glibc) instead of FROM scratch, with the runtime libs lbug/openssl
  need (libssl3, libstdc++6, zlib1g, libzstd1).

- macOS: building lbug from source hits std::format, whose
  floating-point to_chars/from_chars Apple's libc++ only supports
  from macOS 13.3 onward. Bump artifacts.yml's mac job
  MACOSX_DEPLOYMENT_TARGET from 12.0 to 13.3.

Also fix Dockerfile_rudof's ENTRYPOINT, which used exec-form and never
actually expanded $BINARY_NAME so the image could never run; and fix
the `as`/`AS` FROM casing lint warning.

## 0.3.17

The comments below gather changes between 0.3.14 and 0.3.17.

### Added
- `connect <db>` command: opens (or creates) a database and stores the connection details in a TOML file (default `.rudof-connection.toml`) so stateless commands can reuse them (discussions #747, #748). `--backend <BACKEND>` selects the backend (default and, for now, only connectable value: `lbug`/LadybugDB) and is persisted in that file, so more backends can be added later without another CLI-shape change.
- `--backend` (already shared by `data`/`node`/`query`/`shacl`/`shacl-validate`/`shex-validate`/`validate`) is now also the flag `connect` uses, replacing the pg_db-specific `--engine`/`DbEngine`, which have been removed — `lbug` is now one more value of the same `BackendSpec` type/`--backend` flag rather than a separate concept. `--backend lbug` is accepted everywhere `--backend` is, but on RDF-loading commands it's a deliberate not-yet-implemented seam: rudof can derive a property graph from RDF (`load`/`ddl`) but can't yet read one back out as RDF, so selecting `lbug` there gives a clear, specific error rather than a silent no-op or a generic "wrong backend" message — see [discussion #747](https://github.com/rudof-project/rudof/discussions/747).
- `ddl` command: derives a property graph schema from RDF data and emits DDL for the `cypher` or `gql` dialect (`--dialect cypher|gql`), without touching a database.
- `load` command: validates RDF data against SHACL shapes and copies it into a LadybugDB property graph database (node/rel tables derived from the data; `--skip-validation` copies without validating). Replaces the earlier `lbug load-shacl`.
- `query --dialect cypher` mode to run a Cypher query (given via `-q`/`--query`, same flag as SPARQL — file, URL, `-`, or inline text) against a LadybugDB database selected via `--db <PATH>` or a connection details file. `--dialect` defaults to `sparql`.
- `connect`/`ddl`/`load`/`query --dialect cypher` are now documented and covered by tests as `rudof shell` subcommands too (see [shell docs](docs/src/cli_usage/shell.md#working-with-a-ladybugdb-database)); no code changes were needed since the shell already dispatches through the same command enum as the top-level CLI.
- Python bindings gained the LadybugDB property graph database integration: `connect_pg_db`, `pg_db_ddl`, `load_pg_db`, `query_cypher` (returning a native Python object via `pythonize` rather than a Rust debug string), plus `DbEngine`/`DdlDialect` enums. This closed a functional-parity gap: the CLI/shell versions of these commands were implemented directly in `rudof_cli` against the `lbug` crate and were unreachable from Python; the underlying logic now lives in `rudof_lib` (`rudof_lib/src/api/pg_db/`, following the same operations-trait/builder/implementation pattern as `pgschema`/`shacl`) and `rudof_cli`'s commands were refactored into thin callers of it. `load`'s SHACL validation now reuses `rudof_lib`'s existing `load_shacl_shapes`/`validate_shacl` operations instead of a hand-rolled duplicate. `query --dialect cypher`'s row output changed from Rust's `{:?}` debug format to one JSON object per line.
- SHACL validation report can now record *why* a `(node, shape)` pair conforms, not just why it fails. Two new `[shacl]` config keys (`store_errors`, `store_evidences` — see [Config reference](docs/src/references/config.md#shacl--shacl-validation)), settable via `--no-errors`/`--with-evidences` on `shacl-validate`/`validate`, independently control what ends up in the `ValidationReport` (4 combinations; default unchanged: violations only). The `-r details`/`-r compact` table output shows evidence rows marked `Conforms` in green alongside the violation rows, including one per-shape summary row per conforming `(node, shape)` pair (e.g. "conforms to `:PersonShape`") in addition to the finer per-constraint-component evidence (`sh:datatype`, `sh:minCount`, ...) — `evidence_shapes_only`/`--evidences-shapes-only` keeps just the per-shape summaries when the full detail is too much. Internally, the SHACL validator's `(node, shape)` memoization cache was migrated to `rudof_typing`, the same generic cache abstraction the ShEx validator already used.
- SHACL now supports recursive (self-referencing) shapes — a shape whose property must itself conform to the same (or another) shape, previously always rejected as a "dependency graph has cycles" error, even for schemas where the cycle could never actually be reached by real data. `[shacl].recursion_semantics`/`--recursion-semantics` (`shacl-validate`/`validate`) selects how a cyclic shape reference is resolved: `cautious` (default) — least fixpoint, a node caught in an otherwise-ungrounded cycle does not conform; `brave` — greatest fixpoint, it does conform as long as that's self-consistent; `none` — reject the shapes graph outright, restoring the old behavior. A cycle that also involves a negating constraint (`sh:not`, `sh:xone`, ...) is supported too, as long as it's *stratified*: every such constraint must target a shape that doesn't itself depend on any recursion, so its answer can be settled independently of the recursive part — the classical Datalog stratification condition. A cycle where negation instead reaches back into a recursive shape (its own, or a different one's) has no well-defined order to resolve it in, and is still always rejected, under every recursion semantics. See [Recursive shapes](docs/src/cli_usage/shacl_validate.md#recursive-shapes).
- `shacl -r internal` now reports each shape's recursion status — not recursive, positive recursive, stratified recursive, or non-stratified recursive — in a "Recursive shapes" section, alongside the existing shapes-graph/dependency-graph dump.

## 0.3.13
### Added
- `shex-validate --strategy dereference`: for Wikibase endpoints (Wikidata, MaRDI), answer lookups by dereferencing each entity's IRI over HTTP instead of SPARQL.
- `[logging]` config section (`logging.level`), settable at runtime via the shell's `config set`, to change the tracing filter without restarting.
- Ctrl-C in the shell now cancels only the running command; a second Ctrl-C still force-exits. Session state and the shell itself survive.
- Python bindings now cover PG Schema, prefix management, and RDF-config, plus `check_shex`, precompiled ShEx schema caching, and `dereference`; CLI/shell gained a matching `shex-check` command, a `resolvers` shell command, and finer-grained `reset` targets (`shex-validation`/`shacl-validation`/`pgschema-validation`).

### Fixed
- Python bindings' `reset_validation_results()` no longer silently wipes the loaded ShEx schema; it and the new `reset_shacl_validation`/`reset_pgschema_validation` now clearly document and correctly scope what they clear.
- SPARQL requests now send a policy-compliant User-Agent, avoiding Wikidata's restrictive anonymous-scraping throttling tier; `Retry-After` on a 429 is honored in full instead of capped, and the client backs off proactively after one.
- SPARQL retries now also cover connection timeouts/resets, not just HTTP error statuses.
- `-s`/`-m` CLI arguments accept prefixed names (e.g. `es:E371`) like the shell already did, instead of erroring "file does not exist".

### Changed
- `outgoing_arcs_from_list`/`incoming_arcs_from_list` now issue a UNION of fully-bound triple patterns instead of `FILTER(?p IN (...))`, which SPARQL engines optimize far better.
- Default `--max-steps` raised from 100 to 1000.
- Progress logging for long-running SPARQL/dereference operations moved from `info!` to `debug!`, scoped to rudof's own crates by default.

### Removed

## 0.3.11
- Shell: Tab now lists all matching subcommand names instead of silently cycling through them, and completes the `endpoint` command's argument against registered endpoint names, `config`'s own subcommand against `get`/`set`, and `config get`/`config set`'s `KEY` argument against every dotted key path in the effective config.
- Shell: `data`, `shex`, `shacl`, `dctap`, `pgschema` and `service` now print a short stats line (e.g. "N triples loaded") when loading something new, instead of dumping the full content; a bare call still shows what's loaded in full.
- Shell: `data FILE --merge` merges into the currently loaded RDF/PG data instead of replacing it, which is now the shell's default.
- Added a `sparql` command to load and show a SPARQL query without running it; `query` now runs a query loaded this way when called bare.
- Added a "Config reference" page to the docs, documenting every `rudof.toml` setting.
- Added `RdfDataConfig::load_endpoint_description` to register a SPARQL endpoint (under its own `name` field) from a local TOML file, and `endpoint FILE.toml` in the shell to register and activate one this way.
- Shell: a resource argument (`shex -s`, `shacl -s`, `sparql -q`, `shapemap -m`, ...) can be a prefixed name (`es:E10`) instead of a full URL, expanded against the session's default prefixes or the active endpoint's own prefixes before loading — e.g. `endpoint wikidata` then `shex es:E10` loads `https://www.wikidata.org/wiki/Special:EntitySchemaText/E10`.
- ShEx schemas can now be serialized as RDF (Turtle, N-Triples, RDF/XML, TriG, N3, N-Quads), using the ShExR vocabulary — e.g. `rudof shex -s schema.shex -r turtle`, or in the shell, `shex schema.shex` then `shex -r turtle`. Available everywhere a ShEx result format can be chosen: the CLI, the shell, the MCP server's `shex` tool, and the Python bindings (`ShExFormat.Turtle`/`NTriples`/`RdfXml`/`TriG`/`N3`/`NQuads`). The generated RDF always declares `sx:` for the ShExR vocabulary, plus whatever prefixes the source ShExC schema itself declared.
- Added the reverse direction too: a ShEx schema can now be *loaded* from ShExR RDF (Turtle, N-Triples, RDF/XML, N-Quads) as well as serialized to it — e.g. `rudof shex -s schema.ttl -f turtle` — available everywhere a ShEx schema can be loaded: the CLI, the shell, the MCP server's `show_shex`/`check_shex` tools, and the Python bindings.

### Fixed
- Fixed ShEx validation against a live SPARQL endpoint (e.g. `endpoint wikidata` + `shex-validate`) being able to hang forever: incoming-arc lookups now fetch only the predicates a shape actually needs (instead of a node's entire incoming-triple set), SPARQL requests carry a timeout, and transient 502/503/504 responses are retried like 429 already was. `shex-validate --max-steps` (previously parsed but unused) and the engine's step limit (previously configured but never checked) now actually abort validation with a clear error instead of running unbounded.
- Fixed `pgschema`'s "Labels do not match" error printing the record's own labels on both sides, making every label mismatch look like identical strings instead of showing the type's actual expected labels.
- Fixed the ShEx pretty-printer omitting a schema's trailing newline, which could make the shell overwrite the last line of a `shex`/`shacl` command's output with the next prompt.
- Shell: a panic raised deep inside any command (a bug, as opposed to a normal error) is now caught, reported like any other error, and the session keeps running instead of the whole shell crashing.
- Fixed error messages (in the shell and the top-level CLI) being printed with their text duplicated — several error types embed their full wrapped-cause text into their own message, which used to be repeated a second time by the generic "print every link in the cause chain" formatting; each genuinely new piece of information is now printed once, on its own line.
- The leading "Error:" label on error messages (in the shell and the top-level CLI) is now printed in red when the target stream supports color, following the same `NO_COLOR`/TTY detection already used elsewhere.
- Fixed `RdfVocabulary::base_iri()` (used by `RdfVocab`, `ShexRVocab`, `XsdVocab`, etc.) caching its result in a `static` shared across *all* vocabularies instead of one per vocabulary, so whichever vocabulary ran first in the process silently won for every other one — corrupting, e.g., ShExR's `sx:` prefix depending on call order.

### Changed
- The default `Wikidata`/`DBpedia`/`UniProt` endpoints are now defined as TOML files under `rudof_rdf/endpoints/`, embedded at compile time, instead of hardcoded in Rust — every `*.toml` file added there is registered automatically, so adding or editing a default endpoint no longer requires a code change.
- `EndpointDescription` gained a required `name` field, which is now the registered key (rather than a config-file table key or file stem); endpoint name matching (`-e`/`--endpoint`, the shell's `endpoint` command and its completion) is case-insensitive, so `wikidata`, `Wikidata` and `WikiData` all resolve the same endpoint.

### Removed
- Removed `RdfDataConfig::with_wikidata`/`with_dbpedia`/`with_uniprot` (superseded by the TOML-file-backed defaults above); use `load_endpoint_description`/`with_endpoints` instead.

## 0.3.10
### Added
- `prefixes` functionality added to shell so one can interatively manage default prefix declarations adding new ones, removing new ones or changing existing ones.
- Handling multiline input in the shell so it is possible to use the shell to define data, queries or shapes that require multiple lines.

### Fixed
- Fixes issue #730: exponential ShEx validation time on nested/chained shapes. `Engine::prove` now memoizes `(node, shape)` proof results across recursive calls, so each pair is proved at most once instead of once per path. Proofs that assumed a pair still being proved higher up the recursion stack are excluded from the cache, so validation results are unchanged.

### Changed
- The default output of shell is now in ShExC format and in SHACL it is Turtle to accomodate to the popular formats.
- Allow native SHACL builds without the SPARQL builds. PR #771

### Removed

## 0.3.9

### Added
- Added `rudof shell`, an interactive REPL that keeps loaded data/schema/etc. across commands, with `endpoint` and `reset` built-in commands.
- Added `--generator-config` to `rudof generate` for fine-grained data generation settings (entity distribution, cardinality, field generators, ...).

### Fixed
- fix(shapemap fail color): It was printing the default FAIL color in Green instead of Red
- Fixed default Wikidata/basic prefix maps using `https://` instead of `http://`, which broke resolving `wd:`, `rdf:`, `xsd:`, etc. against real data.
- Fixed `reset` leaving a stale compiled ShEx validator behind, letting a shapemap load silently succeed against an already-reset schema.
- Fixed `rudof_generate`'s config file requiring fields that were documented as optional, breaking minimal config files.

### Changed
- We moved NoMatchReason to its own module

## 0.3.8

### Added
- We refactored the way configuration files work in rudof as described in [this PR](https://github.com/rudof-project/rudof/pull/749) with a layered system

### Changed
- We replaced the dependency from `bincode` by `postcard` #745

### Fixed
- Solves stack overflow with FHIR files #739
- Improves some of the ShEx error messages solving issue #742
- Improves the non-deterministic behaviour of SHACL with negative cycles detection solving issue #735

## 0.3.7
### Added
- Adds support for disjunctions in ShEx extends
- Now SHACL `NativeEngine` validator parses `sh:sparql` with `sparql` feature (#707)
- Added SHACL Path serialization (#728)
### Fixed
- Fixed issue #724 extra line breaks in ShEx validation output
- Fixed multiple SPARQL constraints for SHACL validation (#707)
- Fixed ShEx validation output (#733, #734)
- Fixes non-deterministic behavior of SHACL negative cycles detection (#735)
### Changed
- Solves issue #721. Change the behaviour with recursive shapes in SHACL to give an error.
  In the future we should attempt recursive shapes with non-negative cycles and use least-fixpoint semantics as suggested in the paper.

### Removed

## v0.3.6

### Fixed
- fix(sparql): fix SPARQL endpoint validation and add rate limiting and caching
- fix(cli): fix CLI to allow node command with endpoint backend and no data input, and add --endpoint/-e shortcut for endpoint backend
- fix(shex): resolve shapemap prefixes from data/schema sources
- fix(sparql): fix SPARQL endpoint validation and add rate limiting and caching

### Added
- feat(rbe): report mandatory values in empty-candidates errors
- feat(shex,rbe): explain why triple expression matching failed
- feat(config): add missing `genid` prefix to the default config.
- feat(shex): report why references failed in FailedPending errors

## v0.3.5
### Added
- #706: added emacs bindings by @ericprud
### Fixed
- #708: allow node command with endpoint backend and no data input, and add --endpoint/-e shortcut for endpoint backend
- #698: Add more information about error messages in ShEx validation

## v0.3.4
### Added
- #533: Add rudof MCP server to Model Context Protocol registry
### Fixed
- #703: Replaced independent tokio runtimes with a shared one

## v0.3.3
### Added
- #682: QLever Docker backend + RdfBackend strategy pattern

### Fixed
- #688: Issues with negative cycles, blank node focus nodes, and IRI regex matching in ShEx
- #655: Support for JSON and CSV formats in SPARQL SELECT Queries

## v0.3.2
### Added
- #660: Added support to Nix
- #672: Support for SPARQL-based constraints in SHACL (SHACL)
- #685: Validation of edge types in PGSchema (pgschema), changed option to validate pgschema so it is `pgschema-validate` instead of `pg-schema-validate`.
- #633: Support for Start semantic actions in ShEx (ShEx)
- #663: Pattern flags (ShEx)
- #667: Support for ShapeExternal (EXTERN) delegation in the validator (ShEx)
- #676: External shape resolver selection in CLI / MCP / Python
- #652: Solved issue with Extends in ShEx (ShEx)

### Fixed
- #665: Language stem BCP-47 subtag matching (shex)
- #676: FRACTIONDIGITS facet rejects decimals with trailing zeros (shex)
- #678: EXTRA predicates not consulted during ShEx validation (non-matching arcs incorrectly fed to RBE)
- #680: Relative IRI shape labels not resolved in ShEx validation testsuite

### Changed
- #669: Improve MCP metadata

## v0.3.1
### Added
Tests for stats on rudof_generate and upgrade stats.json with the information of the dataset #653

## v0.2.19
### Added
- #624: Allow prefixes when converting to turtle issue
- #645: Implement ^ inverse in ShEx validator
- #635: Add IriNormalizationMode with lax/strict parsing
- #585: Implement the inverval algorithm for optimal RBE checking

### Fixed
- Solves issue #647 by adding a method `set_default_base_prefixes` which sets the default base in `PrefixMap`. It also changes the behaviour of `qualify` in `PrefixMap` to use the default base and show the IRIs that belong to the default base in relative mode.
- Bug with min cardinality was not passed down, now is fixed solving issue #648
- Solves issue #635 allowing node parameters without angle brackets
- Solves issue #626 to allow importing relative IRIs
- Fixes some dependencies on pgschema issues #619, #618 and #617
- Solves issue #648: Fix bug min cardinality in rudof generate
- Solves issue #643: fix(shex_validation): numeric value set term equality + XSD lexical form validation
- Solves issue #641: Shape label not found in a ShEx with a relative IRI as start
- Fixed SHACL error handling
- Enhanced arc references in MemoryGraph
- Fixed regex in InputSpec builder to accept win absolute paths

### Changed
### Removed

## v0.2.18
### Added
- Now its possible to add new prefixes when converting data with the data command
- Added an IriRegistry trait to allow us to index IriS in some rudof subcrates

### Fixed
- Solves issue #629: IMPORT with relative IRIs when loading local ShEx schemas

## v0.2.17
- Solves issues #617, #618 and #618 about updating rustemo in PGSchema, the old documentation of pgschema binary and an un-needed dependency on test-digg in PGSchema. We renamed the `pgschema/src/main.rs` as a candidate to be removed because in principle we should unify the CLI for PGSchema features in the rudof binary to avoid a multiplication of binaries. The `pgschema/src/docs` should be removed or integrated in the `docs` folder.
- Solves issue #616 initializing the store using `check_store` so it is possible to do SPARQL queries to resolve shape maps when validating ShEx.
- Several SHACL performance improvements, including SHACL validation algorithm parallelization

## v0.2.16

### Fixed
- Solves issue #584 by changing `InputSpec` and allowing three different behaviours:
    - Function `InputSpec::str(...)` can be used to create a plain string
    - Function `parse_from_str` can be used to get an `InputSpec` from a string. It has a new parameter `allow_plain_str` which if `false` will complain if the file doesn't exist, and if `true` allows a plain string.
    - Implements `FromStr` assuming but not allowing plain strings to avoid confusing errors.

## v0.2.15

### Changed

- Semantics of labels in `pgschema` now works as a set of sets of labels which is converted to disjunctive normal form. The pgschema parser has been adapted to use groupings in labels like `(A | B) & (B | C)`.

## v0.2.14

### Changed
- Updated some dependencies
- Now `iri_s` crate has been moved to `rudof_iri`

## v0.2.13
### Fixed
- Problem with MCP panicking, issue #604

### Changed
- Unified `shacl_ast`, `shacl_ir`, `shacl_rdf` and `shacl_validation` crates into a single `shacl` crate

## v0.2.12

### Added
- `rudof_generate`: Added generation-time conformance metrics in `*.stats.json` with:
  - `triple_validity_percentage`
  - `shape_translation_loss_percentage`
- `rudof_generate`: Added conversion coverage accounting for ShEx/SHACL to unified constraints (`original_schema_constraints` and `represented_constraints_in_unified`).
- `rudof_generate`: Added new runnable conformance scenarios under `rudof_generate/examples/conformance_cases`.
- Implemented import in ShEx solving issue #589
- Support to materialize #574 which now can be used in combination with the Map extension in ShEx to transform RDF data into other RDF data using source and target shapes.
### Fixed
- Regression in command line that didn't accept either data or endpoint
- Regression in CLI that didn't merge RDF files by default. Solves also issue #595

### Changed
- `rudof_generate`: Updated README statistics example and coverage notes to document the new conformance metrics output.
### Removed


## v0.2.11

### Fixed

- Solved issue #582 with an error in RBE
- Solved issue #583 about a regression in CLI accepting shapemap as optional parameter

## v0.2.10

- This release was not done because there was a change quickfix in the middle

## v0.2.9

### Added
- Added documentation for the `rudof_lib` crate (#455)
- Added documentation for the `python` crate (#430)
- Added option to visualize ShEx internal representation
- Added option to visualize ShEx as JSON and JSONLD (the same as ShExJ)
- First implementation of semantic actions with two extensions: Test (https://shex.io/extensions/Test/) and Map (http://shex.io/extensions/Map), issue #570
- Integrated SHEx testsuite in CI #563

### Fixed
- Fixed issue #577: MCP server failed to initialize in VS Code due to a strict initialization sequence
- Fixed issue #530: Reviewed and refactored Python examples
- Fixed issue #548: Corrected `NumericLiteral` equality to compare numeric values instead of variant types (resolves ShEx test suite failures)
- Fixed issue #550: Resolved ShEx lexer bug where floats were tokenized as integers, breaking parsing
- Fixed issue #575: Where inheritance between shapes that had recursion were not taken into account
- Fixed issue #571 allowing to pass a context with subject, predicate and object in semantic actions

### Changed
- Refactored `rudof_lib` crate (#455); updated Python and `rudof_mcp` crates to use the new API
- Updated `pyrudof` Jupyter notebook tutorials to align with the new API (#577)

## v0.2.8

### Added
- Support for more than one value in ValueShape in DCTAP
- Added support to visualizing more comples Shapes wihch can have references in ShEx and DCTAP

### Fixed
- Small error in DCTAP with prefix maps in value shapes
- Removed 2 unwraps in convert that panicked when the formats to convert to ShEx were wrong

## v0.2.7

### Fixed
- Removed unneeded dependency on `rust_decimal_macros` from `rudof_rdf`
- Solved issue #531: ShEx validation fails when using multiple a [...] constraints for different classes in the same shape
- Solved issues #526, #520, #506 and #513 about prefix maprelative IRIs issue and automatic Python docs examples generation with tests
- Refactored Internal CLI implementation: #418, #433

### Added
- Added command to generate Shell completion scripts #524
- Added more query formats: #523
- Added support to dereference shapemaps against a base IRI #521

## v0.2.6
### Fixed
- Relative IRIs are now parsed consistently in shapemaps, RDF data and ShEx solving issue #520
- All the python default values are configured properly (as is stated in the docs).
Also fixed an issue related #516 to remove an openssl dependency.
- Fixes #514.

### Changed
- Option `show-schema` has been changed to use the negatable pattern with `show_schema` as a flag that can be overriden by `no_show_schema` which seems more ergonomic.
- trait `Deref` renamed as `DerefIri` and method `deref` as `deref_iri` to avoid conflicts with the existing `deref` keyword

## v0.2.5

### Fixed

Repaires Jobs for macos publishing

## v0.2.3/v0.2.4

### Fixed

Change in docker publishing artifact so it works. Issue: https://github.com/rudof-project/rudof/issues/505

## v0.2.2
### Added
- Now the shex validator continues validating a shapemap in case a shape label is not found. The previous behaviour failed. Issue #502

### Changed
- shex_validator: validate_shapemap2 renamed to validate_shapemap

## v0.2.1
### Added
- New methods in Python's prefixmap so it can be tested and we publish a new version

### Changed
- Shapemaps allow an optional trailing comma instead, [issue 501](https://github.com/rudof-project/rudof/issues/501)

## v0.2.0

We created a new minor release 0.2.0 to reset the number (0.1.149) and to reflect that this is the first release contains several contributions from 2 new core developers: @samuel-bustamante and @algarfer

### Added
- Option validation mode = PGSchema in rudof_cli

### Fixed
- Regression bug in handling of prefixmap declarations: https://github.com/rudof-project/rudof/issues/497
- Unimplemented behaviour in regular bag expressions like `(a;b)*` has now been implemented

### Changed
### Removed

## v0.1.148

### Added
- Improved rudof_generate

## v0.1.147

### Added
### Fixed
### Changed

- Syntax of PGSchema data has been aligned with [YARSPG](https://github.com/lszeremeta/yarspg)

### Removed

## v0.1.146
### Fixed
- Small bug that was opening an interactive window when running plantuml commands

## v0.1.145
## Added
- Visualization of ShEx results as CSV
- Visualization of PGSchema validation results as CSV

## Fixed
- Some extra info! messages

## v0.1.144
## Fixed
- Bug in node information when depth was bigger to 1 which was ignoring predicates

## v0.1.143
## Added
- SHACL tools for MCP server
- ShEx tools for MCP server

## Fixed
- Support for YARSPG grammar in Property graphs
- Improved MCP server to follow best practices

## Changed
- Removed several todo!s in shex2uml converter

## v0.1.142
## Added
- Support for SPARQL extension of shapemaps and node selectors
- Support for triple patterns in shapemaps and node selectors

## v0.1.141
## Added
- `node` information accepts a new parameter `outgoing_depth` to declare the number of neighbours from a node that are shown

## Fixed
- Improved the error messages when there is no PLANTUML variable declaration

## v0.1.140
### Added
- Methods to return the list of validation results in SHACL and to get information from those results

## v0.1.139
### Added
- Visualization of subject, predicate and objects in triple terms now have customizable colors and styles solving issue #381

## v0.1.138
### Added
- Added experimental feature to support Property Graphs and Property graph schemas (PGSchema)

### Fixed
- Recovered the option to get tracing information from RUST_LOG variable
- Improved the visualization of SHACL validation results which were not presenting the path in property shapes

## v0.1.137
### Added
- More documentation in MCP server
- First support for recursive shapes in SHACL. At this moment, the compiler detects recursive SHACL and classifies in stratified schemas (non-negative cycles) and non-stratified schemas (negative cycles) whose semantics can be more difficult to implement. It also does a first implementation of recursive schemas, which is not yet well tested. This can solve issue #238
- Issue solved: #358 MCP server for ShEx validation, progress toward: #325

### Fixed

### Changed
- GraphValidation::from_path now takes as argument an `AsRef<Path>`
- The SHACL internal representation now has a dependency graph

## v0.1.137
- Improved information about errors when reading SHACL shapes graphs
- Added checking on recursive shapes

## v0.1.136
### Added
- Documentation to MCP server

### Fixed
- `node` indicates if a node is not found in the RDF data

## v0.1.135
### Added
- SHACL 1.2, added first version with suppport for `sh:reifierShape` and `sh:reificationRequired`
- MCP_SERVER: added documentation
- Python bindings: added bindings for Rudof_Generate

## v0.1.134
### Fixed

- Issue with SPARQL queries that used annotation syntax updating Oxigraph to 0.5.2

## v0.1.132
### Added
- Parameter `-e` to specify templates-folder in shex2html and dctap2html conversion

## v0.1.131
### Added
- Support for query in MCP_Server

### Fixed
- trimming shape ids and property ids in DCTAP to support extra whitespaces
- Added `_:` to show blank nodes in SPARQL results

## v0.1.130
### Added
- Added `query` tools to MCP server

## v0.1.129
### Added
- `merge` parameter to `read_data` and `read_data_str` to indicate if we want to merge the RDF data read with the current one or replace it


## v0.1.128
### Added
- text_signature to pyrudof methods

## v0.1.127
### Added
- Added `data` tools to MCP server
- Added option to show node info without colors

## v0.1.126

### Fixed
- Issue with dctap2uml which was using all the triples in all endpoints for the generation!

## v0.1.125
### Added
- `list_use_endpoints` and `list_endpoints` to rudof and pyrudof

### Changed
- The behavior of `reset_all()` only clears the use_endpoints but keeps the list of available endpoints

## v0.1.124
### Added
- default_config.toml is now read at compile time and contains a default config file with some endpoints like dbpedia, wikidata, uniprot, etc.
- added list_endpoints to PyRudof
- Improved visualization of node information using termtree, now it shows the incoming/outgoing using arrow glyphs
- node_info in Python bindings

### Changed
- Moved node_formatter from rudof_cli to rudof_lib so it can be reused by Python bindings, CLI and MCP

### Fixed
- A problem with node information that was showing extra `<` and `>` characters

### Removed
- folder shex_compact_winnow which was no longer used

## v0.1.121
### Added
- `mcp` command now starts rudof as an MCP server. First contribution by @samuel-bustamante
- Solved issue #349 to replave dependency on ptree for termtree
- Started to have a list of known SPARQL endpoints identified by key like `wikidata`, `dbpedia`, etc.
- show_table() to SPARQL query results (QueryResults) in rudof and pyrudof
- Solves issue #351
- Solves issue #349 thanks to patch made by @jonassmedegaard

### Fixed

### Changed
- The import in ShEx schemas supports `IriOrStr` in order to handle relative IRIs. Now the base IRI that is passed is the current folder.
- Changed initialization of rudof to return a potential error in case there is some problem with RudofConfig

### Removed

## v0.1.120
### Added
- Visualization of results of ShEx validation as nice tables leveraging on [tabled](https://docs.rs/tabled/latest/tabled/) crate
- Option to sort the results of ShEx validation by either node, shape, status
- Pretty prints the results of SPARQL queries as tables
- Added option to show results of ShEx validation with details
- Started to pretty print results: reasons already have pretty print qualifying IRIs, pending validation errors

### Fixed
### Changed
### Removed

## v0.1.119
### Added
- Support to visualize a single shape in a ShEx schema with the option `--label` in CLI (issue 341)
- Restored support for Excel files in DCTAP
- Added support to export validation results as lists of tuples (node, shape, validatioStatus) in Python

### Fixed
### Changed
### Removed

## 0.1.118
### Added
- Support for `generate` integrating the code from `data_generator` (Diego)

### Changed
### Removed


## 0.1.117
### Added
- Support for imports in ShEx

### Changed
- We moved the contents of ShEx Compact crate to ShEX AST because when we resolve imports, we need to parse the imported ShEx schema so there it is necessary to know which formats we are importing

### Removed
- crates `shex_compact` and `shapemap` will no longer be published as independent crates and will instead be part of `shex_ast`.


## 0.1.116
### Added
- ShEx validation now supports (min/max)(In/Ex)clusive, stems and stem ranges for IRIs, literals and languages
- Added support for Start in validation
- ShEx testsuite status: Passed: 1053, Failed: 91, Skipped: 22, Not implemented: 0

### Fixed
- Several errors in ShEx validation
- Issue #338 about empty shapes
- Issue #309 about IRI ranges

## 0.1.115
### Added
- `run_query_endpoint` in pyrudof and rudof

### Fixed
- `read_shacl` in pyrudof which was trying to read from string instead of from a file

## 0.1.113
### Added
- More support for SPARQL queries in rudof and pyrudof
- We had several issues and published several minor releases

## 0.1.108
### Fixed
- We found a problem with SPARQL queries that were returning no results
- Repaired problem with xsd:dateTime



## 0.1.107
### Added
- Added the possibility to read different elements from file paths or URLs. We removed the suffix `_path` for all the methods that read from those inputs. We keep only the `_str` suffix for methods that read from a string. For example, `read_data(input, ...)` allows the input to be a URL, a file path or stdin (which can be useful in linux pipes), while `read_data_str(input, ...)` requires the input to be a string.
- Added `read_shapemap(input,...)` which was required by issue #329.

### Fixed
- We found a issue when validating datatype literals because we were not handling
### Changed


### Removed

## 0.1.105
### Added
### Fixed
### Changed
- Updated dependency on oxigraph to 0.5.0 solving issue #335

### Removed

## 0.1.104
### Added
- Added more information to MIE files

### Fixed
- Tried to improve the error message when parsing ShEx files that have an undeclared alias according to issue #331

### Changed

### Removed


## 0.1.103
### Added

### Fixed
- GraphCollection in service description contains a collection of named graphs (before was a collection of graph descriptions)
- The parser now parses also the available graphs

### Changed


### Removed

## 0.1.102
### Added
- Comparison between schemas
- Added documentation about comparison between schemas
- Published Windows amd-64 Python wheel
- Added parsed title in SPARQL service description from property dcterms:title

### Fixed
- Cleaned and Clippied the code that we did in a hurry during Biohackathon

### Changed
- The behavour of `base` which was assumed to be None by default and now can be passed as a command line option.

### Removed


## 0.1.93
### Added
### Fixed
- Repaired a problem with the parser with case insensitive keywords like IRI, BnodE, etc.
- Repaired python bindings

### Changed
### Removed

## 0.1.92
### Added

This release has been created during the [Biohackathon 2025](https://2025.biohackathon.org/) where we have been adding several features by quick demands of the attendees. It is possible that not all the features have been thoroughly tested, but those features are demanded by users and we plan to improve them in future releases.
- Initial support for comparing 2 schemas
- Initial support to read rdf_config files

### Fixed
### Changed
### Removed

## 0.1.90
### Added
- Added serialize_current_shex to pyrudof
- Added read_service_description, serialize_service_description to rudof_lib and pyrudof
- Added data2plantuml_file to pyrudof

### Fixed
### Changed
- from_reader in ServiceDescription now accepts a `io::Read` instead of a `BufRead`.
- Refactored run_service to be based on rudof lib

### Removed


## 0.1.89
### Added

- Added support for SHACL Paths, sh:uniqueLang, flags in sh:pattern, sh:qualifiedValueShape
- Added support for severities and printing validation results with colors

### Fixed
- Error in sh:hasValue when the value was a literal
- sh:lessThan and sh:lessThanOrEquals now return the expected errors

### Changed
### Removed


## 0.1.88
### Added

Support for lessThan, lessThanOrEquals, equals and disjoint
### Fixed
### Changed
### Removed

## 0.1.87
### Added
- Support for SHACL validation of: deactivated, closed, ignoredProperties

### Fixed

- Error with datatype test from SHACL validation

### Changed
- Command line interface for `shacl` option now suppports information from RDF data or Schema to have an interface similar to `shacl-validate`

## v0.1.86
### Added
### Fixed
### Changed
- Updated dependency on py03 to use 0.25.1, it required adding Sync to Cond trait
### Removed


## v0.1.84
### Added
- Support for JSON-LD oslving issue #295
### Fixed
### Changed
### Removed

## v0.1.83 - 2025-08-21

### Added

Method `data2plantuml` to rudof Python bindings

### Fixed

Issue #312 changing the behaviour of RDF/XML and NQuads parsers which were generating empty RDF graphs for incorrect RDF files instead of raising an error. Those empty RDf graphs didn't raise violations when they were validated.

### Changed
### Removed

## [v0.1.82] - 2025-08-20
### Added
- Updated oxigraph dependencies to 0.5.0-beta.2 which supports RDF 1.2
- Remove the feature `rdf-star` replacing `rdf-star` by `rdf-12`.
- Some examples with RDF 1.2 features
- Visualization of RDF graphs leveraging on PlantUML

### Fixed

### Changed
- Started implementing deactivated
- Added an UMLConverter trait to handle both ShEx2UML and RDF2UML

### Removed

## [v0.1.81] - 2025-07-13

Repaired a bug that was found when obtaining the neighbours of a node in an endpoint.

## [v0.1.80] - 2025-07-11

- Added the possibility to convert between ShEx to ShEx (with different formats) and SHACL to SHACL (with different formats) to the `convert` command in the command line.
- Refactor the SHACL Intermediate representation
- Added support to language ValueSetValue in ShEx, i.e. constraints like `[ @en ]` (issue #304)

## [v0.1.79] - 2025-06-30

- Internal refactor in SHACL validator to use SHACL Internal Representation with an independent representation from the `Rdf` trait which allows it to be applied to different implementations of the `Rdf` trait.

## [v0.1.77] - 2025-06-24

- Added support for (min/max)(in/ex)clusive
- Repaired bug in minLength
- Solved typo in documentation

## [v0.1.72] - 2025-06-14

- Removed dependency on lazy_static!
- Added `shacl_rdf` and `shacl_ir` crates
- Created a folder `oxrdf_impl` that contains the implementations for the traits defined at the top level using the `oxrdf` library
- Renamed internal srdf traits and files. Some conventions, we will prepend `S` to the concrete structs or enums defined by SRDF, so instead of `Literal` we use `SLiteral`, keeping `Literal` for the trait name.
   - file `srdf_basic.rs` => `rdf.rs`
   - trait `Query` => `NeighsRDF`
   - trait `Sparql` => `QueryRDF`
   - trait `SRDFBuilder` => `BuildRDF`
   - struct `Literal` => `SLiteral`
   - struct `Triple` => `STriple`



## [v0.1.71] - 2025-05-28

- Disabled Xlsx support given the problem with Calamine in order to publish Python version of rudof

## [v0.1.70] - 2025-05-26

- Added implementation of ShEx validator that follows the [paper](https://labra.weso.es/publication/2017_semantics-validation-shapes-schemas/)
- There is [a problem](https://github.com/rudof-project/rudof/issues/291) with calamine's dependency from DCTAP which doesn't allow us to publish in crates.io. We are waiting for calamine to publish an official release because it seems the patch only works to build the system, but prevents us to publish to crates.

## [v0.1.65] - 2025-05-14

- Set reqwest dependency on rustls to disable openssl which gives several problems

## [v0.1.64] - 2025-05-14

- Added check on recursion with negative cycles in ShEx
- Added different result formats in ShEx like JSON

## [v0.1.63] - Skipped

## [v0.1.62] - 2025-03-29

- Changed dependency from [serde_yaml_ng](https://github.com/acatton/serde-yaml-ng) to [toml](https://docs.rs/toml/latest/toml/)
- Removed dependency in rbe_tests from serde_yaml_ng to use plain JSON for the test_suite

## [v0.1.60] - 2025-03-11

- Changed dependency from [serde_yml](https://doc.serdeyml.com/serde_yml/index.html) to [serde_yaml_ng](https://github.com/acatton/serde-yaml-ng) according to #278
- Changed Iri trait to add Ord constraint so IRIs can be ordered solving issue #276

## [v0.1.59] - 2025-01-01

- Fixes bug in feature added to solve issue #227 for local files which are relative that it didn't generate an absolute IRI. Now it does.
- Added option to SHACL2ShEx converter to optionally add `rdf:type` declaration for each `sh:targetClass` declaration. Previously, this behaviour was not optional and now it can be disabled.
- Fixes option to generate `rdf:type` for `sh:targetClass` declarations when there are more than one (previously it generated one rdf:type for each target class, and not it generates a value set).

## [v0.1.58] - 2024-12-31

- Solves issue #227 to automatically generate a base URL from the local file name or URL.

## [v0.1.57] - 2024-11-14

- Simple release to bump a new version that solve a issue with pyrudof in Google Colab

## [v0.1.56] - 2024-11-14

- Added `variables()` and `find` to QuerySolution class in pyrudof

## [v0.1.55] - 2024-11-14

- Added methods to show query solutions in rudof and pyrudof

## [v0.1.54] - 2024-11-13

- Added query to rudof and pyrudof

## [v0.1.53] - 2024-11-13

- Added serialization of RDF data from rudof and pyrudof

## [v0.1.52] - 2024-11-1

- Added `endpoints` to `RdfDataConfig` to contain a list of built-in endpoints
- Added prefixmap as a parameter to create `SRDFPARQL` endpoints
- Solved problem when asking information about a node in wikidata endpoint
- Added `config()` method to obtain `rudof` config
- Improved `add_endpoint()` in pyrudof to search for the list of built-in endpoints in RDFDataConfig

## [v0.1.51] - 2024-10-31

- Added `read_data_path` to `pyrudof`

## [v0.1.50] - 2024-10-31

- Fix: We repaired some export issues on UmlGenerationMode and the `__repr__` methods which were not properly generated.

## [v0.1.49] - 2024-10-30

- Implemented Display for ShapeMap, ShEx-schema and SHACL-schema
- Added `__repr__` to ShapeMap, ShExSchema and SHACLSchema
- Added `update_config` to rudof and pyrudof

## [v0.1.48] - 2024-10-29

- Minor release to force re-publication

## [v0.1.47] - 2024-10-29

- Changed the way that we represent enums in Python to use proper enums with default values
- Added `read_shacl_str` and `read_shacl_path` to pyrudof

## [v0.1.46] - 2024-10-29

- Added default values to `pyrudof` to allow a more flexible API
- minor release to include RDFFormat and ReaderMode in export list of `pyrudof`

## [v0.1.45] - 2024-10-29

- Changed the order of parameters in `read_shex_str`, `read_data_str` in `pyrudof`
- `RDFFormat` added in `pyrudof`
- `ReaderMode` added in `pyrudof`
- `reset_all` added in `pyrudof`

## [v0.1.44] - 2024-10-29

- `add_endpoint` added in `rudof_lib` and `pyrudof_lib`
- `reset_shacl` added in `rudof_lib` and `pyrudof_lib`

## [v0.1.43] - 2024-10-28

Minor release to add DCTAP for pyrudof

## [0.1.40] - 2024-10-28

- Added more features to the rudof_lib like the serialization of ShEx, SHACL and Shapemaps which is also mirrored in the Python bindings.
- Added shex2uml python bindings

## [0.1.37] - 2024-10-28

- Added more features to the rudof_lib like the serialization of ShEx, SHACL and Shapemaps which is also mirrored in the Python bindings

## [0.1.36] - 2024-10-27

- Python bindings based on rudof_lib to validate ShEx and SHACL

## [0.1.35] - 2024-10-25

- More refactoring on main to depend on rudof_lib for SHACL, issue #201
- Implemented Display for SHACL Validation report which shows the results with colors

## [0.1.34] - 2024-10-23

-Some refactoring on main to depend on rudof_lib and check if it works

## [0.1.33] - 2024-10-22

- Internal release to just change the README in rudof_lib

## [0.1.32] - 2024-10-22

- Created crate [`rudof_lib`](https://crates.io/crates/rudof_lib) which will act as the main library entry point for `rudof`. In the future, this crate could be called `rudof`.
- Refactor of main to invoke `rudof_lib`
- Added [`ResultShapeMap`](https://docs.rs/shapemap/latest/shapemap/result_shape_map/struct.ResultShapeMap.html) as the result of ShEx validation. One improvement is that now the results can appear with colors.

## [0.1.31] - 2024-10-20

- Added more information to docs
- Implemented more features of Service description
- Added Accept headers to `InputSpec` so it provides basic content negotiation
- Added ShExConfig to improve configuration of options that involve ShEx
- Added literals to shape maps
- Improved aesthetics of docs #170

## [0.1.30] - 2024-08-10

- Added support for imports #159
- Solved typo xslsx -> xlsx #176

## [0.1.29] - 2024-09-30

- Added option to use xlsx directly in tap2shex conversion
- Updated version of serde_yml to 0.0.12

## [0.1.28] - 2024-09-30

- First version that handles directly Excel spreadsheets in DCTAP. Issue #82
- Repaired small bug in DCTAP where headers with leading or trailing whitespaces where not properly parsed
- Unified dependencies on serde-yml #160
- Expose API to retrieve SHACL validation reports #164
- Fixed github action that was giving errors when publishing Python bindings #151

## [0.1.27] - 2024-09-25

- Added support for picklist values in DCTAP
- Added support for picklist values in DCTAP2ShEx
- Added support for simple value set values in ShEx to UML

## [0.1.26] - 2024-09-20

- Added support for SPARQL query options. New command called: `query`
- Added support for handling SPARQL service descriptions. New command called: `service`
- Changed the TAPConfig parameter of command `dctap` so it can use the same config file as option `tap2shex`

## [0.1.25] - 2024-09-11

- Small change removing an empty config file to solve issue #155

## [0.1.24] - 2024-09-10

- Added more configuration parameters for RDF data and Shacl data which allow, for example to define a default base IRI which can be used to resolve relative IRIs solving issue #149

## [0.1.23] - 2024-09-09

- Added option for partial views of UML class diagrams which can be useful when visualizing large ShEx schemas
- Improved the templates so they show metadata about the generation and a navigation bar
- Repaired a bug in the behaviour of force-overwrite which was appending to the file instead of overwriting its contents

## [0.1.22] - 2024-09-07

- Added the possibility to embed the SVG diagram in the HTML pages that are generated

## [0.1.21] - 2024-09-05

- Small release with a small improvement in the way we handle empty rows in DCTAP

## [0.1.20] - 2024-09-01

- Added option to get schemas from files, URIs or stdin (-) which was also implemented to data, solving issue #135
- Small release after moving the project to a standalone rudof-project organization

## [0.1.19] - 2024-08-30

- Added option to generate simple information about ShEx schemas
- Repaired bug in strict/lax reader mode that was not being taken into account

## [0.1.18] - 2024-08-28

- Added support for nquads and RDF/XML as input data formats
- Added more flexibility for NQuads parser to continue parsing in case of errors
- Added more flexibility of RDF parser to parse RDF lists in case there are more than one rdf:first predicate.

## [0.1.17] - 2024-08-28

- Repaired bug in DCTAP when a row has an empty shape_id and it was creating an empty shape instead of assuming the previous one
- Added support for first version of SHACL to ShEx converter

## [0.1.16] - 2024-08-22

- This release only changes the name of the python bindings from rudof to pyrudof and adds a first submodule convert for checking if it works

## [0.1.15] - 2024-08-19

- Solves issue #115 adding annotations to the ShEx compact printer
- Takes into account annotations to generate labels in HTML and UML conversion from ShEx

## [0.1.14] - 2024-08-14

- Added support for using URLs in command line. The system attempts to dereference the URI and parses its content.
- Added support for parsing placeholders in DCTAP generating new properties for each one
- Added support for extends in DCTAP

## [0.1.13] - 2024-08-13

- `data` option now serializes the RDF data to one of the existing RDF data formats (previous version were generating an internal representation of the graph).
- Added support for using `-` as a marker for stdin so `rudof` can be used in a Linux pipe

## [0.1.12] - 2024-08-13

- Changed the one line description of the commands according to issue #77
- First version which allows several RDF data files in the command line #100
- Repaired small bug in the validate option because two options had the same long name: mode

## [0.1.11] - 2024-08-12

- Repaired error #91 adding a force-overwrite option to the command line
- Changed command line name from `rdfsx` to `rudof`

## [0.1.6] - 2024-08-09

- Added more features to SHACL validation: #94
- Added more control about syntax highlighting on terminal:
  - Avoiding to include colors when the output goes to a file in ShEx generation options
- Added config parameter to some of the options in the Command line tool so the user can configure the behaviour: validate, convert, dctap, node

## [0.1.5] - 2024-07-30

- Added options in command line to pass config files in YAML
- Repaired bug in DCTAP resolution of IRIs

## [0.1.4] - 2024-07-28

- Added 2 separate options for shacl-validate and shex-validate, keeping the generic validate option
- Repaired bug on UML visualization that didn't show link names
- Added direct SVG/JPG generation from DCTAP files

## [0.1.3] - 2024-07-27

- Generation of HTML views from ShEx based on Minininja templates which allow better customization
- Direct conversion from DCTAP to UML and HTML views
- Generation of UML visualizations in SVG and PNG
- Basic support for SHACL validation and added shacl-validation crate

## [0.1.2] - 2024-07-17

- Added descriptions to subcommands in command line
- Added more options in DCTAP: property and shape labels, and value constraints
- Added direct conversion from DCTAP to HTML and UML
- More options for HTML views

## [0.1.1] - 2024-07-12

- Added basic support for generating HTML views from ShEx schemas, #60

## [0.1.0] - 2024-07-05

- Added fields: mandatory, repeatable, valueDatatype and valueShape to DCTAP
- Repaired spelling errors in README issue #73

## [0.0.15] - 2024-07-04

- First version with support for conversion from ShEx schemas to UML

## [0.0.14] - 2024-07-02

- First version with initial support for DCTap to ShEx converter, issue #54
- Refactor on shapes converter to accomodate more conversions each of them in its own folder
- First version which publishes also Python bindings

## [0.0.13] - 2024-06-22

- First version with initial support for ShEx to SPARQL converter, issue #67

## [0.0.12] - 2024-06-17

- Changed CLI name from `sx` to `rdfsx`
- First attempt to added basic support for DCTap
- Code cleaned with Rustfmt and Clippy by [MarcAntoine-Arnaud](https://github.com/MarcAntoine-Arnaud).

## [0.0.11] - 2024-06-08

- This version in mainly a maintainance version updating some dependencies
- Started project DCTAP to handle DCTAP files
- Updated some dependency versions
  - oxrdf = "0.2.0-alpha.2"
  - regex = "1.10.4"

## [0.0.10] - 2024-01-29

- [issue 32](https://github.com/rudof-project/rudof/issues/32) ShEx parser works as an iterator per statement allowing to show debug information by statement. Debug information can be controlled by the environment variablt RUST_LOG. A value of "debug" for that variable will print more information.
- Updated dependency versions
    oxrdf = "0.2.0-alpha.2"
    oxttl = "0.1.0-alpha.2"
    oxrdfio = "0.1.0-alpha.2"

## [0.0.9] - 2024-01-19

- Removed `shex_pest`, `shex_antlr` and `validation_oxgraph` folders because their code is no longer used.
- Added time option to `sx_cli`
- Repaired bug in `shex_compact` that failed with node constraints followed by cardinality without space
- More support to read SHACL as RDF
- Merged [srdf_graph](https://crates.io/crates/srdf_graph) and [srdf_sparql](https://crates.io/crates/srdf_sparql) crates into [srdf](https://crates.io/crates/srdf), the former crates will no longer be maintained as their code is integrated in `srdf`.
- Added option `--output` to CLI so the users can choose if the output goes to terminal or to a file
- Changed dependency from [rio_api](https://crates.io/crates/rio) and [rio_turtle](https://crates.io/crates/rio_turtle) to [oxttl](https://crates.io/crates/oxttl) and [oxrdfio](https://crates.io/crates/oxrdfio) which seem to be more actively maintained now.

## [0.0.7] - 2024-01-07

In this release we added support for SHACL by defining the [`shacl_ast`](https://crates.io/crates/shacl_ast) crate.

Other changes:

- Renamed the project from shex_rs to shapes_rs to indicate that the project intends to support both ShEx and SHACL.
- Merged the [srdf_graph](https://crates.io/crates/srdf_graph) and [srdf_sparql](https://crates.io/crates/srdf_sparql) crates into [srdf](https://crates.io/crates/srdf).
- Added more combinators and documentation examples to rdf_parser in order to document the RDF parser combinators approach. See, for example, the doc for the [map method](https://docs.rs/srdf/latest/srdf/srdf_parser/trait.RDFNodeParse.html#method.map).

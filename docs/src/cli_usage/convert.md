# rudof convert

`rudof convert` converts a schema from one data modeling language to another, or to a UML diagram, HTML pages or a SPARQL query.

These are the languages:

| Language | `-m` | `-x` | Default input format |
| --- | --- | --- | --- |
| ShEx | `shex` | `shex` | `shexc` |
| SHACL | `shacl` | `shacl` | `turtle` |
| DCTAP | `dctap` | `dctap` | `csv` |
| [CoShaMo](#coshamo) | `coshamo` | `coshamo` | `yaml` |
| [rdf-config](#rdf-config) | `rdf-config` | `rdf-config` | `yaml` |

A [UML diagram](#from-uml) can also be the input, with `-m uml`. Its input format is `plantuml`.

Each language converts to all the others. Each language also converts to these outputs:

| Output | `-x` | From |
| --- | --- | --- |
| UML diagram | `uml` | All the languages |
| HTML pages | `html` | All the languages |
| SPARQL query | `sparql` | All the languages |
| ShEx shape map, from the targets | `shapemap` | SHACL, CoShaMo and rdf-config |

The conversions between languages have two steps. rudof first converts the input to CoShaMo, and then it converts the CoShaMo model to the output. If a language cannot represent a part of the model, the conversion returns an error.

UML diagrams, HTML pages and SPARQL queries also come from the CoShaMo model. These outputs do not need all the features of a schema. The conversion skips what the model does not have.

The main options are:

| Option | Description |
| --- | --- |
| `-m`, `--input-mode` | The input language: `shacl`, `shex`, `dctap`, `coshamo`, `rdf-config` or `uml`. |
| `-x`, `--export-mode` | The output: `shex`, `shacl`, `dctap`, `coshamo`, `rdf-config`, `shapemap`, `uml`, `html` or `sparql`. |
| `-s`, `--source-file` | The input file, URL, or `-` for stdin. |
| `-f`, `--format` | The input format, for example `shexc`, `turtle`, `csv`, `yaml` or `plantuml`. The default depends on the input language. |
| `-r`, `--result-format` | The output format, for example `shexc`, `turtle`, `csv`, `yaml`, `plantuml`, `svg` or `png`. |
| `-o`, `--output-file` | The output file. The default is the terminal. |
| `-t`, `--target-folder` | The output folder, for HTML and rdf-config. |
| `--shapemap` | A shape map, from ShEx to SHACL. It becomes the targets of the shapes. |
| `-c`, `--config-file` | A configuration file, for example with DCTAP prefixes. |

The mode is the language (CoShaMo, DCTAP, rdf-config, SHACL, ShEx), and the format is its serialization. For example, ShEx has a compact syntax (ShExC) and a JSON syntax (ShExJ).

## Prerequisites
`svg` and `png` output needs an external drawing tool. This applies to UML diagrams from `convert` and `shex`, and to RDF graphs from `data`. rudof supports two tools. `--viz-engine` selects one:

| Engine | `--viz-engine` value | Default? | What it needs |
|---|---|---|---|
| [PlantUML](https://plantuml.com/) | `plantuml` | Yes | Java, plus the PlantUML jar |
| [Graphviz](https://graphviz.org/) | `graphviz` | No | The `dot` command on `PATH` |

### PlantUML (default)

Download the [command line JAR file](https://plantuml.com/download) and set the `PLANTUML` environment variable to point to it:

```sh
export PLANTUML=/path/to/plantuml.jar
```

PlantUML also requires [Java](https://www.oracle.com/java/technologies) 8 or higher to be installed. To make sure that it is installed, run:

```sh
java --version
```

### Graphviz

Install Graphviz with the package manager of your system, so that the `dot` command is on the `PATH`. Unlike PlantUML, Graphviz needs no environment variable:

```sh
# Debian/Ubuntu
sudo apt-get install graphviz
# macOS (Homebrew)
brew install graphviz
```

To make sure that it is installed, run:

```sh
dot -V
```

### Interactive diagrams

The `html` result format writes the diagram as an interactive web page. You can drag the boxes with the mouse, zoom with the mouse wheel and pan the background. A double click on a box opens its link. This output needs no external tool. `--viz-engine` selects the JavaScript library that draws the page:

| Library | `--viz-engine` value | Default for `html`? |
|---|---|---|
| [D3](https://d3js.org/) | `d3` | Yes |
| [Cytoscape.js](https://js.cytoscape.org/) | `cytoscape` | No |
| [JointJS](https://www.jointjs.com/) | `jointjs` | No |

The page is a single file. It loads the library from the jsDelivr CDN, so the web browser needs internet access. The `html` format works with `data`, `shex` and `convert` with the `uml` mode:

```sh
rudof convert -s simple.shex -m shex -x uml -r html --viz-engine cytoscape -o simple_cytoscape.html
```

The `plantuml` and `graphviz` engines cannot write `html`, and the `d3`, `cytoscape` and `jointjs` engines cannot write `svg` or `png`. rudof reports an error for these combinations.

#### Diagram layouts

The `[viz]` table of the [configuration file](../references/config.md#viz--diagram-appearance) changes how the diagram looks. Every engine reads it. By default, the page uses a force layout with straight connectors. The `layered` layout puts the boxes in rows that follow the connectors. Graphviz computes the position of each box and the shape of each connector. For example, this is `layered.toml`:

```toml
[viz]
layout = "layered"
edges = "orthogonal"
```

```sh
rudof convert -s simple.shex -m shex -x uml -r html -c layered.toml -o simple_layered.html
```

The `circular` and `radial` layouts also use Graphviz. The page loads Graphviz in the web browser, so you do not need to install it.

`rudof config -c layered.toml` shows the effective settings:

```toml
[viz]
layout = "layered"
edges = "orthogonal"

[viz.d3]
```

The `graphviz` and `plantuml` engines also read `[viz]`. For example, `lr.toml` draws the diagram from left to right, with orthogonal connectors:

```toml
[viz]
direction = "left_to_right"
edges = "orthogonal"
```

```sh
rudof convert -s simple.shex -m shex -x uml -r svg --viz-engine graphviz -c lr.toml -o simple_lr.svg
```

With PlantUML, `rudof shex -s simple.shex -r plantuml -c lr.toml` writes these lines at the start of the diagram:

```text
@startuml
hide empty members
left to right direction
skinparam linetype ortho
```

### Choosing a visualization engine

To use Graphviz instead of PlantUML, add `--viz-engine graphviz`. It works on every command with `svg` or `png` output: `data`, `shex` and `convert`:

```sh
rudof convert -s simple.shex -m shex -x uml -r svg --viz-engine graphviz -o simple.svg
```

Both engines use the same style configuration, so the `svg` or `png` output looks the same with either engine. To change the colors of UML class diagrams, see [`[shex2uml].class_skin`](../references/config.md#shex2umlclass_skin) in the configuration reference.

### Example files

Some examples on this page use these files. Download them to follow the examples:

```sh
curl -o book.csv https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/dctap/book.csv
curl -o simple_shacl.ttl https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/simple_shacl.ttl
curl -o simple.shex https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/simple.shex
```

## Configuration files
A [configuration file](../general/configuration.md) sets more parameters of the conversion. It is a TOML file. For example, a DCTAP profile has no prefix declarations, so the configuration file gives them. Download this example:

```sh
curl -o config.toml https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/examples/dctap/book_converter_config.toml
```

The file `config.toml` has these lines:

```toml
[tap2shex]
base_iri = "http://example.org/"

[tap2shex.prefixmap]
dct = "http://purl.org/dc/terms/"
rdf = "http://www.w3.org/1999/02/22-rdf-syntax-ns#"
foaf = "http://xmlns.com/foaf/0.1/"
xsd = "http://www.w3.org/2001/XMLSchema#"
sdo = "https://schema.org/"
ex = "http://example.org/"
```

## CoShaMo

CoShaMo, the Common Shapes Model, is the model that rudof uses between the other languages. It has a YAML syntax. The [README of the `coshamo` crate](https://github.com/rudof-project/rudof/blob/master/coshamo/README.md) describes this syntax and what each language cannot represent.

### From CoShaMo to the other languages

You can write a model by hand. For example, this is `company.yaml`:

```yaml
prefixes:
  ex: http://example.org/
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  ex:Person:
    properties:
      ex:name: { datatype: xsd:string }
      ex:birthDate: { datatype: xsd:date, card: 0..1 }
      ex:worksFor: { shape: ex:Company, card: 0..* }
  ex:Company:
    properties:
      ex:name: { datatype: xsd:string, minLength: 1 }
```

This command converts it to ShEx:

```sh
$ rudof convert -m coshamo -s company.yaml -x shex
prefix ex: <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
ex:Person { ex:name xsd:string; ex:birthDate xsd:date ?; ex:worksFor @ex:Company * }
ex:Company { ex:name xsd:string MINLENGTH 1 }
```

This command converts it to DCTAP:

```sh
$ rudof convert -m coshamo -s company.yaml -x dctap
shapeID,shapeLabel,propertyID,propertyLabel,mandatory,repeatable,valueNodeType,valueDataType,valueConstraint,valueConstraintType,valueShape,note
ex:Person,,ex:name,,TRUE,FALSE,literal,xsd:string,,,,
ex:Person,,ex:birthDate,,FALSE,FALSE,literal,xsd:date,,,,
ex:Person,,ex:worksFor,,FALSE,TRUE,,,,,ex:Company,
ex:Company,,ex:name,,TRUE,FALSE,literal,xsd:string,1,minLength,,
```

A model can also describe triple terms and reifiers. Refer to [Convert schemas with RDF 1.2](../guides/convert-rdf12.md#shex-and-coshamo).

To get SHACL shapes in Turtle, use `-x shacl -r turtle`. For a UML diagram, use `-x uml`.

### From the other languages to CoShaMo

Use `-x coshamo` to see the model of a schema. For example, this command shows the model of the DCTAP profile `library.csv` of [this section](#from-dctap-to-shex):

```sh
$ rudof convert -m dctap -s library.csv -c config.toml -x coshamo
prefixes:
  dct: http://purl.org/dc/terms/
  ex: http://example.org/
  foaf: http://xmlns.com/foaf/0.1/
  rdf: http://www.w3.org/1999/02/22-rdf-syntax-ns#
  sdo: https://schema.org/
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  ex:Book:
    properties:
      dct:title: { or: [{ languageStem: en }, { languageStem: es }], card: 1..*, comment: "One for each language" }
      dct:creator: { nodeKind: NonLiteral, shape: ex:Author, card: 1..* }
      dct:subject: { iriStem: <http://id.loc.gov/>, card: 0..* }
      ex:state: { values: ['"new"', '"used"'] }
      ex:pages: { datatype: xsd:integer, minInclusive: 1, card: 0..1 }
      sdo:isbn: { datatype: xsd:string, pattern: '^[0-9]{13}$', card: 0..1 }
  ex:Author:
    properties:
      foaf:name: { datatype: xsd:string }
```

### From SHACL or ShEx to DCTAP

For example, this is `catalog.ttl`:

```turtle
prefix : <http://example.org/>
prefix sh: <http://www.w3.org/ns/shacl#>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>

:Product a sh:NodeShape ;
  sh:property
    [ sh:path :code ; sh:pattern "^[A-Z]{3}$" ; sh:minCount 1 ; sh:maxCount 1 ] ,
    [ sh:path :price ; sh:datatype xsd:decimal ; sh:minInclusive 0 ; sh:minCount 1 ] ,
    [ sh:path :status ; sh:in ( "active" "retired" ) ; sh:maxCount 1 ] .
```

```sh
$ rudof convert -m shacl -s catalog.ttl -x dctap
shapeID,shapeLabel,propertyID,propertyLabel,mandatory,repeatable,valueNodeType,valueDataType,valueConstraint,valueConstraintType,valueShape,note
:Product,,:code,,TRUE,FALSE,,,^[A-Z]{3}$,pattern,,
:Product,,:price,,TRUE,TRUE,literal,xsd:decimal,0,minInclusive,,
:Product,,:status,,FALSE,FALSE,literal,xsd:string,active|retired,picklist,,
```

A DCTAP profile is only a table, so it cannot represent all the schemas. For example, this is `three.shex`:

```shex
prefix : <http://example.org/>
:Triangle CLOSED { :side . {3} }
```

The error of the conversion has all the reasons:

```sh
$ rudof convert -m shex -s three.shex -x dctap
Error: Conversion error: Conversion error from 'shex' to 'dctap' with input format 'shexc' and output format 'default': The model has no conversion to DCTAP: http://example.org/Triangle has CLOSED; http://example.org/Triangle has the cardinality 3, in http://example.org/side
```

A DCTAP file does not have prefix declarations. To convert it from DCTAP again, write the prefixes in a [configuration file](#configuration-files).

A profile also has no targets. The conversion does not write them, and it does not return an error.

## From DCTAP
[DCTAP](https://www.dublincore.org/specifications/dctap/) describes application profiles as tables. The [Dublin Core Application Profiles Working Group](https://github.com/dcmi/dctap) develops it.

### From DCTAP to ShEx

For example, this is the profile `book.csv`:

```csv
shapeID    , propertyID    , propertyLabel,mandatory, repeatable, valueNodeType,valueDataType,valueConstraint,valueConstraintType,valueShape,note,severity
BookShape  , dct:title     , Title        ,TRUE     , FALSE     , Literal      ,rdf:langString,,,,,Violation
BookShape  , dct:creator   , Author      , FALSE    , TRUE      , IRI BNODE    ,,,,AuthorShape,,Warning
BookShape  , sdo:isbn      , ISBN-13     , FALSE    , FALSE     , Literal      ,xsd:string,,,,"Just the 13 numbers, no spaces or separators.",Violation
BookShape  , rdf:type      , Type        , TRUE     , FALSE     , IRI          ,,sdo:Book,,,,Warning
AuthorShape, rdf:type      , Type        , TRUE     , TRUE      , IRI          ,,foaf:Person,,,,Warning
AuthorShape, foaf:givenName, Given name  , FALSE    , TRUE      , Literal      , xsd:string,,,,,
AuthorShape, foaf:familyName,Family name , FALSE    , TRUE      , Literal      , xsd:string,,,,,
```

This command converts it to ShEx. The [configuration file](#configuration-files) has the prefixes `dct`, `sdo` and the others:

```sh
$ rudof convert -m dctap -s book.csv -x shex -c config.toml
prefix dct: <http://purl.org/dc/terms/>
prefix ex: <http://example.org/>
prefix foaf: <http://xmlns.com/foaf/0.1/>
prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
prefix sdo: <https://schema.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
ex:BookShape {
    dct:title rdf:langString // <http://www.w3.org/2000/01/rdf-schema#label> "Title";
    dct:creator NONLITERAL AND @ex:AuthorShape * // <http://www.w3.org/2000/01/rdf-schema#label> "Author";
    sdo:isbn xsd:string ? // <http://www.w3.org/2000/01/rdf-schema#label> "ISBN-13"
    // <http://www.w3.org/2000/01/rdf-schema#comment> "Just the 13 numbers, no spaces or separators.";
    rdf:type  [ sdo:Book ] // <http://www.w3.org/2000/01/rdf-schema#label> "Type"
}
ex:AuthorShape {
    rdf:type  [ foaf:Person ] + // <http://www.w3.org/2000/01/rdf-schema#label> "Type";
    foaf:givenName xsd:string * // <http://www.w3.org/2000/01/rdf-schema#label> "Given name";
    foaf:familyName xsd:string * // <http://www.w3.org/2000/01/rdf-schema#label> "Family name"
}
```

rudof converts all the columns of DCTAP:

| DCTAP | ShEx |
| --- | --- |
| `shapeID`, `propertyID` | A shape and a triple constraint |
| `shapeLabel`, `propertyLabel`, `note` | The annotations `rdfs:label` and `rdfs:comment` |
| `mandatory`, `repeatable` | A cardinality |
| `valueNodeType`, `valueDataType` | A node constraint |
| `valueShape` | A reference to a shape |
| `picklist`, or a `valueConstraint` without a type | A value set |
| `IRIstem`, `languageTag` | A value set with stems, such as `[ @en~ @es~ ]` |
| `pattern` | A pattern |
| `minLength`, `maxLength`, `minInclusive`, `minExclusive`, `maxInclusive`, `maxExclusive` | `MINLENGTH`, `MAXLENGTH` and the other facets |

The column `extendsID` is an extension of rudof. It has the shapes that a shape extends.

A cell can have several datatypes or shapes with spaces between them. The values of a picklist are IRIs if `valueNodeType` is `IRI`, and literals if it is `literal`. In other cases, `ex:a` is an IRI and `red` is a string.

A name such as `<http://example.org/a>` is a full IRI. For example, this is `library.csv`:

```csv
shapeID,propertyID,mandatory,repeatable,valueNodeType,valueDataType,valueConstraint,valueConstraintType,valueShape,note
ex:Book,dct:title,TRUE,TRUE,literal,,en|es,languageTag,,One for each language
ex:Book,dct:creator,TRUE,TRUE,IRI bnode,,,,ex:Author,
ex:Book,dct:subject,FALSE,TRUE,IRI,,http://id.loc.gov/,IRIstem,,
ex:Book,ex:state,TRUE,FALSE,literal,,new|used,picklist,,
ex:Book,ex:pages,FALSE,FALSE,,xsd:integer,1,minInclusive,,
ex:Book,sdo:isbn,FALSE,FALSE,,xsd:string,^[0-9]{13}$,pattern,,
ex:Author,foaf:name,TRUE,FALSE,,xsd:string,,,,
```

```sh
$ rudof convert -m dctap -s library.csv -f csv -x shex -r shexc -c config.toml
prefix dct: <http://purl.org/dc/terms/>
prefix ex: <http://example.org/>
prefix foaf: <http://xmlns.com/foaf/0.1/>
prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
prefix sdo: <https://schema.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
ex:Book {
    dct:title  [
        @en~ @es~
    ] + // <http://www.w3.org/2000/01/rdf-schema#comment> "One for each language";
    dct:creator NONLITERAL AND @ex:Author +;
    dct:subject  [ <http://id.loc.gov/>~ ] *;
    ex:state  [ "new" "used" ];
    ex:pages xsd:integer MININCLUSIVE 1 ?;
    sdo:isbn xsd:string /^[0-9]{13}$/ ?
}
ex:Author { foaf:name xsd:string }
```

### From DCTAP to UML

This command draws the profile as an SVG image. For a PNG image, use `-r png`. For a web page, use `-r html`:

```sh
rudof convert -m dctap -s book.csv -x uml -r svg -c config.toml -o book.svg
```

To use Graphviz instead of PlantUML, add `--viz-engine graphviz`. See [Choosing a visualization engine](#choosing-a-visualization-engine).

### From DCTAP to HTML

These commands write the HTML pages to the folder `book_html`. The folder `templates` has the [templates](#from-shex-to-html) of the pages:

```sh
mkdir book_html
rudof convert -m dctap -s book.csv -x html -t book_html -e templates -c config.toml
```

## From SHACL
### From SHACL to ShEx

This command converts SHACL shapes to a ShEx schema:

```sh
rudof convert -m shacl -x shex -s simple_shacl.ttl -f turtle -o simple.shex
```

The converter supports a subset of SHACL:

| SHACL | ShEx |
| --- | --- |
| Node shapes | Shapes |
| Property shapes outside a node shape, or with targets | Shapes with one property |
| `sh:deactivated true` | No constraint |
| `sh:property` with a predicate as `sh:path` | A triple constraint |
| `sh:property` with the `sh:inversePath` of a predicate | An inverse triple constraint, such as `^:p .` |
| `sh:minCount`, `sh:maxCount` | A cardinality |
| `sh:datatype`, `sh:nodeKind` | A node constraint |
| `sh:nodeKind sh:TripleTerm` | `TRIPLE` |
| `sh:in` | A value set, such as `[ :a "b"@en 1 ]` |
| `sh:hasValue` | `EXTRA :p { :p [ :a ] }`, or a value set if the property has only one value |
| `sh:languageIn` | A value set with language stems, such as `[ @en~ @fr~ ]`. The value `"*"` is `rdf:langString` |
| `sh:nodeKind` with a `sh:pattern` that is the start of the values | A value set with a stem, such as `[ :c~ ]` |
| `sh:minLength`, `sh:maxLength` | `MINLENGTH`, `MAXLENGTH` or `LENGTH` |
| `sh:pattern`, `sh:flags` | A pattern, such as `/^a/i` |
| `sh:minInclusive`, `sh:maxInclusive`, `sh:minExclusive`, `sh:maxExclusive` | `MININCLUSIVE`, `MAXINCLUSIVE`, `MINEXCLUSIVE`, `MAXEXCLUSIVE` |
| `sh:node` | A reference to a shape, or a nested shape |
| `sh:class` | `EXTRA a { a [ :Class ] }` |
| `sh:and`, `sh:or`, `sh:not` | `AND`, `OR`, `NOT` |
| `sh:xone` | A combination of `AND`, `OR` and `NOT` |
| `sh:closed`, `sh:ignoredProperties` | `CLOSED` |
| `sh:order` | The order of the triple constraints |
| `sh:reifierShape`, `sh:reificationRequired` | A reifier block, such as `{\| :source IRI \|} +` |
| `sh:qualifiedValueShape`, `sh:qualifiedMinCount`, `sh:qualifiedMaxCount`, `sh:qualifiedValueShapesDisjoint` | `EXTRA`, or several triple constraints on the same predicate |

rudof reports an error for any other constraint and for [property paths](#shacl-features-that-shex-does-not-have). `sh:name` and `sh:description` become the annotations `rdfs:label` and `rdfs:comment`. The ShEx schema does not include targets, messages and severities, because they do not change which nodes conform to a shape. To keep the targets, [convert them to a shape map](#from-shacl-targets-to-a-shape-map).

A property shape can be outside a node shape, and it can have targets. In ShEx, it is a shape with one property. A shape with `sh:deactivated true` accepts every node, so its constraints are not in the ShEx schema. In a closed shape, the predicate of a deactivated property shape is still valid. For example, this is `names.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Name a sh:PropertyShape ;
  sh:targetClass :Person ;
  sh:path :name ;
  sh:datatype xsd:string ;
  sh:minCount 1 .

:Employee a sh:NodeShape ;
  sh:property [ sh:path :code ; sh:minCount 1 ; sh:maxCount 1 ] ;
  sh:property [ sh:path :fax ; sh:minCount 1 ; sh:deactivated true ] .
```

```sh
$ rudof convert -m shacl -x shex -s names.ttl -f turtle -r shexc
prefix sh: <http://www.w3.org/ns/shacl#>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
prefix : <http://example.org/>
:Employee { :code . }
:Name { :name xsd:string + }
```

rudof reports an error if the value of `sh:deactivated` is a SHACL 1.2 node expression, because the result can depend on the data.

For example, this is `person.ttl`:

```turtle
PREFIX :    <http://example.org/>
PREFIX sh:  <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person a sh:NodeShape ;
  sh:property [ sh:path :ssn ; sh:pattern "^\\d{3}-\\d{2}-\\d{4}$" ; sh:maxCount 1 ] ;
  sh:property [ sh:path :age ; sh:datatype xsd:integer ; sh:minInclusive 18 ; sh:maxExclusive 67 ; sh:maxCount 1 ] ;
  sh:property [ sh:path :nick ; sh:datatype xsd:string ; sh:minLength 2 ; sh:maxLength 2 ] .
```

```sh
$ rudof convert -m shacl -x shex -s person.ttl -f turtle -r shexc
prefix : <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
prefix sh: <http://www.w3.org/ns/shacl#>
:Person {
    :age xsd:integer MININCLUSIVE 18 MAXEXCLUSIVE 67 ?;
    :nick xsd:string LENGTH 2 *;
    :ssn  /^\d{3}-\d{2}-\d{4}$/ AND NOT BNODE ?
}
```

In SHACL, a blank node never satisfies `sh:pattern`, `sh:minLength` and `sh:maxLength`. In ShEx, the label of a blank node can satisfy them, so rudof adds `NOT BNODE` if it is necessary.

The ShExC grammar has no character classes such as `\d`. rudof accepts `\d`, `\s`, `\w` and `\p{L}` as an extension, but other ShEx tools may not read them. The bounds must be numbers, because ShEx cannot compare other literals such as dates.

With `sh:hasValue`, one of the values must be the given one, and there can be others. ShEx needs `EXTRA` for the other values. For example, this is `order.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>

:Order a sh:NodeShape ;
  sh:property [ sh:path :tag ; sh:hasValue :Urgent ] ;
  sh:property [ sh:path :state ; sh:hasValue :Open ; sh:maxCount 1 ] .
```

```sh
$ rudof convert -m shacl -x shex -s order.ttl -f turtle -r shexc
prefix sh: <http://www.w3.org/ns/shacl#>
prefix : <http://example.org/>
:Order EXTRA :tag { :state  [ :Open ]; :tag  [ :Urgent ] }
```

An order can have other tags, but it has only one state, so `:state` needs no `EXTRA`.

ShEx has no operator for `sh:xone`, so rudof writes the alternatives. In each one, the node conforms to one shape and not to the others:

```sh
$ rudof convert -m shacl -x shex -s examples/shacl/xone_shacl.ttl -f turtle -r shexc
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
prefix sh: <http://www.w3.org/ns/shacl#>
prefix ex: <http://example.org/>
ex:XoneConstraintExampleShape { ex:fullName . + } AND NOT {
            ex:firstName . +;
            ex:lastName . +
        } OR NOT { ex:fullName . + } AND { ex:firstName . +; ex:lastName . + }
```

`sh:class` also accepts the instances of the subclasses of a class. The ShEx schema accepts only its direct instances.

#### SHACL features that ShEx does not have

ShEx has no property paths other than inverse predicates. It also has no equivalent of `sh:uniqueLang`, `sh:equals`, `sh:disjoint`, `sh:lessThan`, `sh:lessThanOrEquals` and `sh:subsetOf`. For example, this is `event.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Event a sh:NodeShape ;
  sh:property [ sh:path :title ; sh:minCount 1 ; sh:uniqueLang true ] ;
  sh:property [ sh:path :start ; sh:datatype xsd:date ; sh:maxCount 1 ; sh:lessThan :end ] ;
  sh:property [ sh:path ( :venue :country ) ; sh:nodeKind sh:IRI ] .
```

The conversion to ShEx is an error that lists them:

```sh
$ rudof convert -m shacl -s event.ttl -x shex
Error: Conversion error: Conversion error from 'shacl' to 'shex' with input format 'turtle' and output format 'default': The model has no conversion to ShEx: http://example.org/Event has the constraint lessThan(http://example.org/end) on http://example.org/start, which is not supported in ShEx yet; http://example.org/Event has the constraint uniqueLang on http://example.org/title, which is not supported in ShEx yet; http://example.org/Event has the property path <http://example.org/venue>/<http://example.org/country>, which is not supported in ShEx yet
```

The CoShaMo model has these features:

```sh
$ rudof convert -m shacl -s event.ttl -x coshamo
prefixes:
  sh: http://www.w3.org/ns/shacl#
  "": http://example.org/
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  ":Event":
    properties:
      ":start": { datatype: xsd:date, card: 0..1, lessThan: ":end" }
      ":title": { card: 1..*, uniqueLang: true }
      ":venue/:country": { nodeKind: IRI, card: 0..* }
```

They are also in the UML diagrams and in the HTML pages. The SPARQL queries have the property paths.

### From SHACL targets to a shape map

SHACL shapes have targets, which select the nodes to validate. A ShEx schema has no targets. Its nodes are in a separate [shape map](shapemap.md). The `shapemap` output mode converts the targets to a shape map. For example, this is `staff.ttl`:

```turtle
PREFIX : <http://example.org/>
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person a sh:NodeShape ;
  sh:targetClass :Employee ;
  sh:targetNode :alice ;
  sh:targetSubjectsOf :worksFor ;
  sh:property [ sh:path :name ; sh:datatype xsd:string ; sh:minCount 1 ; sh:maxCount 1 ] .
```

```sh
$ rudof convert -m shacl -x shapemap -s staff.ttl -f turtle
SPARQL '''SELECT DISTINCT ?focus WHERE { ?focus <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>/<http://www.w3.org/2000/01/rdf-schema#subClassOf>* <http://example.org/Employee> }'''@<http://example.org/Person>,
<http://example.org/alice>@<http://example.org/Person>,
{ FOCUS <http://example.org/worksFor> _ }@<http://example.org/Person>
```

The shape map has complete IRIs, so it does not depend on the prefixes of the data. The result format `json` gives the shape map in JSON.

| SHACL target | Shape map |
| --- | --- |
| `sh:targetNode :n` | `:n@:Shape` |
| `sh:targetClass :C`, or a shape that is a class | A SPARQL query. It selects the instances of `:C` and of its subclasses |
| `sh:targetSubjectsOf :p` | `{ FOCUS :p _ }@:Shape` |
| `sh:targetObjectsOf :p` | `{ _ :p FOCUS }@:Shape` |

rudof reports an error for other targets, for example `sh:targetWhere` and blank nodes.

To validate data with ShEx instead of SHACL, convert both parts:

```sh
rudof convert -m shacl -x shex -s staff.ttl -f turtle -r shexc -o staff.shex
rudof convert -m shacl -x shapemap -s staff.ttl -f turtle -o staff.sm
rudof shex-validate -s staff.shex -m staff.sm data.ttl
```

### Specifying base IRI to handle relative IRIs

If the data has relative IRIs, rudof needs a base IRI to resolve them. Set `base_iri` in the `[rdf]` table of the configuration file. For example, this is `examples/config/data_config.toml`:

```toml
[rdf]
base_iri = "http://example.org/"
```

it is possible to specify the conversion as:

```sh
rudof convert -m shacl -x shex -s simple_shacl.ttl -f turtle -o simple.shex -c examples/config/data_config.toml
```

## rdf-config

[rdf-config](https://github.com/dbcls/rdf-config), from DBCLS, describes an RDF dataset with example values. The file `model.yaml` has the subjects, their predicates and the examples. The file `prefix.yaml` has the prefixes.

### From rdf-config to the other languages

For example, this is `model.yaml`:

```yaml
- Entry <http://example.org/entry/1>:
    - a: ex:Entry
    - ex:title:
        - title: "Hemoglobin"
    - ex:version?:
        - version: 3
    - ex:organism*:
        - organism: Organism
    - ex:evidence?:
        - []:
            - ex:date:
                - evidence_date: 2020-05-21
- Organism <http://example.org/organism/9606>:
    - a: ex:Organism
    - ex:name+:
        - name: "Homo sapiens"
```

This is `prefix.yaml`, in the same folder:

```yaml
ex: <http://example.org/>
```

This command converts the model to ShEx:

```sh
$ rudof convert -m rdf-config -s model.yaml -b http://example.org/ -x shex
prefix ex: <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
ex:Entry {
    <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>  [ ex:Entry ];
    ex:title xsd:string // <http://www.w3.org/2000/01/rdf-schema#label> "title"
    // <http://www.w3.org/2004/02/skos/core#example> "Hemoglobin";
    ex:version xsd:integer ? // <http://www.w3.org/2000/01/rdf-schema#label> "version"
    // <http://www.w3.org/2004/02/skos/core#example> 3;
    ex:organism @ex:Organism * // <http://www.w3.org/2000/01/rdf-schema#label> "organism";
    ex:evidence BNODE AND {
            ex:date xsd:date // <http://www.w3.org/2000/01/rdf-schema#label> "evidence_date"
            // <http://www.w3.org/2004/02/skos/core#example> "2020-05-21"^^xsd:date
        } ?
} // <http://www.w3.org/2004/02/skos/core#example> <http://example.org/entry/1>
ex:Organism {
    <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>  [ ex:Organism ];
    ex:name xsd:string + // <http://www.w3.org/2000/01/rdf-schema#label> "name"
    // <http://www.w3.org/2004/02/skos/core#example> "Homo sapiens"
} // <http://www.w3.org/2004/02/skos/core#example> <http://example.org/organism/9606>
```

- Each subject becomes a shape. `-b` gives the start of its IRI. Without it, the IRI starts with the folder of the file.
- Each example value becomes a datatype, a node kind or a reference to a shape.
- The names of the variables become labels, and the examples become `skos:example` annotations.
- A class that only one subject has becomes the target class of its shape. ShEx has no targets. Use `-x shapemap` to get them, or `-x shacl` to get shapes with targets.

rudof reads `prefix.yaml` from the folder of the model. If you read the model from stdin, add the prefixes at the end as a second YAML document, after a line with `---`.

### From the other languages to rdf-config

For example, this is `book.shex`:

```shex
prefix ex: <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
ex:Book { ex:title xsd:string ; ex:pages xsd:integer ? ; ex:author @ex:Author + }
ex:Author { ex:name xsd:string }
```

This command converts it to rdf-config:

```sh
$ rudof convert -m shex -s book.shex -x rdf-config
- Book:
    - ex:title:
        - title: text
    - ex:pages?:
        - pages: 1
    - ex:author+:
        - author: Author
- Author:
    - ex:name:
        - name: text
---
ex: <http://example.org/>
xsd: <http://www.w3.org/2001/XMLSchema#>
```

A schema has no example values, so rudof writes standard values such as `text`. If the schema has labels and `skos:example` annotations, rudof uses them.

The output has the model and the prefixes. To write the files `model.yaml` and `prefix.yaml`, use `-t` with a folder:

```sh
rudof convert -m shex -s book.shex -x rdf-config -t book
```

An example value is not a constraint, so rdf-config cannot represent all the schemas. For example, this is `triangle.shex`:

```shex
prefix : <http://example.org/>
:Triangle CLOSED { :side . {3} ; :color [ "red" "blue" ] }
```

The error of the conversion has all the reasons:

```sh
$ rudof convert -m shex -s triangle.shex -x rdf-config
Error: Conversion error: Conversion error from 'shex' to 'rdf-config' with input format 'shexc' and output format 'default': The model has no conversion to rdf-config: http://example.org/Triangle has CLOSED; http://example.org/Triangle has the constraint [ "red" "blue" ], in http://example.org/color. An example value is not a constraint
```

The [README of the `coshamo` crate](https://github.com/rudof-project/rudof/blob/master/coshamo/README.md#rdf-config) lists what rdf-config cannot represent.

## From ShEx
### From ShEx to SHACL

rudof converts a subset of ShEx to SHACL shapes graphs. For example, this is `people.shex`:

```shex
PREFIX :    <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person { :name xsd:string ; :worksFor @:Company * }
:Company CLOSED { :code . }
```

Use `-r turtle` to get the shapes graph in Turtle. The order of the triples can change between runs:

```sh
$ rudof convert -m shex -s people.shex -x shacl -r turtle
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix : <http://example.org/> .
:Person sh:property _:b0 , _:b1 ;
	a sh:NodeShape .
:Company sh:property _:b2 ;
	sh:closed true ;
	a sh:NodeShape .
_:b0 sh:path :worksFor ;
	sh:order 1 ;
	sh:node :Company ;
	a sh:PropertyShape .
_:b2 sh:minCount 1 ;
	sh:path :code ;
	sh:maxCount 1 ;
	a sh:PropertyShape .
_:b1 sh:minCount 1 ;
	sh:path :name ;
	sh:order 0 ;
	sh:maxCount 1 ;
	sh:datatype xsd:string ;
	a sh:PropertyShape .
```

The converter supports the features in the table of [From SHACL to ShEx](#from-shacl-to-shex). It also supports `EXTRA`, repeated predicates, `|` and groups, as the next section explains. It reports an error for any other constraint. SHACL has nothing like `TOTALDIGITS` and `FRACTIONDIGITS`, so they are errors too.

The triples of a shapes graph have no order, so `sh:order` keeps the order of the properties in the ShEx schema. A shape with one predicate does not need it. The [conversion from SHACL](#from-shacl-to-shex) reads `sh:order`.

`EXTENDS` becomes `sh:node`. The labels and the comments of shapes and properties become `sh:name` and `sh:description`. For example, this is `labels.shex`:

```shex
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>

:Person {
  :name xsd:string // rdfs:label "Name"@en // rdfs:comment "The full name"@en
} // rdfs:label "Person"@en

:Employee EXTENDS @:Person { :salary xsd:integer }
```

```sh
$ rudof convert -m shex -x shacl -r turtle -s labels.shex
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix : <http://example.org/> .
:Employee sh:property _:b0 ;
	a sh:NodeShape ;
	sh:node :Person .
:Person sh:name "Person"@en ;
	sh:property _:b1 ;
	a sh:NodeShape .
_:b0 sh:path :salary ;
	sh:datatype xsd:integer ;
	sh:minCount 1 ;
	a sh:PropertyShape ;
	sh:maxCount 1 .
_:b1 sh:path :name ;
	sh:name "Name"@en ;
	sh:datatype xsd:string ;
	sh:minCount 1 ;
	a sh:PropertyShape ;
	sh:maxCount 1 ;
	sh:description "The full name"@en .
```

rudof reports an error for `EXTENDS` if the shapes have constraints on the same predicate, or if one of them is closed. In ShEx, each triple matches only one of the shapes. In SHACL, every shape sees all the triples.

A ShEx schema does not say which nodes to validate, so the shapes have no targets. Use `--shapemap` to add them.

#### From a shape map to targets

With `--shapemap`, rudof converts a [shape map](shapemap.md) to the targets of the shapes. The shape map uses the compact syntax, and the prefixes of the ShEx schema. For example, this is `staff.shex`:

```shex
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Person { :name xsd:string }
```

This is `staff.sm`:

```text
:alice@:Person,
{ FOCUS :worksFor _ }@:Person
```

```sh
$ rudof convert -m shex -x shacl -s staff.shex --shapemap staff.sm -r turtle
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix : <http://example.org/> .
:Person sh:targetNode :alice ;
	a sh:NodeShape ;
	sh:property _:b0 ;
	sh:targetSubjectsOf :worksFor .
_:b0 sh:maxCount 1 ;
	sh:minCount 1 ;
	a sh:PropertyShape ;
	sh:datatype xsd:string ;
	sh:path :name .
```

The conversion is the inverse of the table in [From SHACL targets to a shape map](#from-shacl-targets-to-a-shape-map). Also, `{ FOCUS a :C }` becomes `sh:targetClass :C`. In SHACL, this target also selects the instances of the subclasses of `:C`.

rudof reports an error if SHACL has no target for a node selector, for example `{ FOCUS :p :o }`, a blank node or another SPARQL query. It also reports an error if you use `--shapemap` in another conversion.

#### Stems and languages

A stem such as `:c~` accepts the values that start with a text. For example, this is `concept.shex`. The labels are in English or in Spanish, and there is one IRI that a broader concept cannot have:

```shex
PREFIX : <http://example.org/>

:Concept {
  :label [ @en~ @es~ ] + ;
  :broader [ :c~ - :c0 ] ?
}
```

```sh
$ rudof convert -m shex -x shacl -r turtle -s concept.shex
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix : <http://example.org/> .
:Concept sh:property _:b0 , _:b1 ;
	a sh:NodeShape .
_:b2 rdf:first :c0 ;
	rdf:rest rdf:nil .
_:b3 rdf:first "es" ;
	rdf:rest rdf:nil .
_:b4 rdf:first "en" ;
	rdf:rest _:b3 .
_:b0 sh:order 0 ;
	sh:minCount 1 ;
	sh:languageIn _:b4 ;
	a sh:PropertyShape ;
	sh:path :label .
_:b5 sh:in _:b2 ;
	a sh:NodeShape .
_:b1 sh:order 1 ;
	sh:pattern "^http://example\\.org/c" ;
	sh:maxCount 1 ;
	sh:not _:b5 ;
	sh:nodeKind sh:IRI ;
	a sh:PropertyShape ;
	sh:path :broader .
```

In ShEx, `@en` is exactly this language, and `@en~` also accepts variants such as `en-US`. In SHACL, `sh:languageIn ( "en" )` accepts the variants too. For the exact language, rudof writes a [node expression](https://www.w3.org/TR/shacl12-node-expr/) of SHACL 1.2, which tests the result of `sparql:lang`. For example, this is `exact.shex`:

```shex
PREFIX : <http://example.org/>

:Concept {
  :label [ @en ]
}
```

```sh
$ rudof convert -m shex -x shacl -r turtle -s exact.shex
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix shnex: <http://www.w3.org/ns/shacl-node-expr#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix sparql: <http://www.w3.org/ns/sparql#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix : <http://example.org/> .
:Concept a sh:NodeShape ;
	sh:property _:b0 .
_:b1 sparql:if _:b2 .
_:b3 sparql:hasLang _:b4 .
_:b5 shnex:var "focusNode" .
_:b4 rdf:first _:b5 ;
	rdf:rest rdf:nil .
_:b6 sparql:equals _:b7 .
_:b8 sparql:lcase _:b9 .
_:b10 sparql:lang _:b11 .
_:b12 shnex:var "focusNode" .
_:b11 rdf:first _:b12 ;
	rdf:rest rdf:nil .
_:b9 rdf:first _:b10 ;
	rdf:rest rdf:nil .
_:b13 rdf:first "en" ;
	rdf:rest rdf:nil .
_:b7 rdf:first _:b8 ;
	rdf:rest _:b13 .
_:b14 rdf:first false ;
	rdf:rest rdf:nil .
_:b15 rdf:first _:b6 ;
	rdf:rest _:b14 .
_:b2 rdf:first _:b3 ;
	rdf:rest _:b15 .
_:b16 sh:expression _:b1 ;
	a sh:NodeShape .
_:b0 sh:path :label ;
	sh:minCount 1 ;
	sh:maxCount 1 ;
	a sh:PropertyShape ;
	sh:node _:b16 .
```

Not all the SHACL validators support node expressions. If the variants are valid, use `@en~`. Then the result only needs SHACL Core.

rudof also writes node expressions for the [RDF 1.2 features of ShEx](../guides/convert-rdf12.md#from-shex-to-shacl). It cannot convert them back to ShEx.

#### Repeated predicates, choices, groups and EXTRA

In ShEx, each triple matches only one triple constraint. In SHACL, the values must satisfy all the property shapes with the same path. For example, this is `product.shex`. A product needs two codes, one string and one integer:

```shex
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Product {
  :code xsd:string ;
  :code xsd:integer
}
```

The SHACL version counts the values of each kind with `sh:qualifiedValueShape`. It also counts all the values, so that no other value is valid:

```sh
$ rudof convert -m shex -x shacl -r turtle -s product.shex
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix : <http://example.org/> .
:Product a sh:NodeShape ;
	sh:property _:b0 , _:b1 , _:b2 .
_:b3 a sh:NodeShape ;
	sh:datatype xsd:string .
_:b4 a sh:NodeShape ;
	sh:datatype xsd:integer .
_:b0 a sh:PropertyShape ;
	sh:maxCount 2 ;
	sh:minCount 2 ;
	sh:path :code .
_:b1 a sh:PropertyShape ;
	sh:qualifiedMaxCount 1 ;
	sh:qualifiedMinCount 1 ;
	sh:qualifiedValueShape _:b3 ;
	sh:path :code .
_:b2 a sh:PropertyShape ;
	sh:qualifiedMaxCount 1 ;
	sh:qualifiedMinCount 1 ;
	sh:qualifiedValueShape _:b4 ;
	sh:path :code .
```

rudof converts these triple expressions:

| ShEx | SHACL |
| --- | --- |
| `:p A ; :p B` | `sh:qualifiedValueShape` for each constraint, and the total number of values |
| `:p A \| :q B` | `sh:or`, where each alternative forbids the predicates of the others |
| `( :p A ; :q B )?`, `( :p A ; :q B ){2,3}` | `sh:or`, with an alternative for each number of repetitions |
| `( :p A \| :q B )*` | The same as `:p A * ; :q B *` |
| `EXTRA :p { :p A }` | `sh:qualifiedValueShape` without the total number of values |
| `EXTRA :p { :p [ :a ] }` | `sh:hasValue :a` |

The result also counts correctly if a value can satisfy several constraints on the same predicate.

SHACL cannot represent a group such as `( :p A ; :q B )*`, because it needs as many values of `:p` as of `:q`. No SHACL Core constraint compares two numbers of values. rudof looks for these groups before the conversion, and reports all of them in one error. For example, this is `calendar.shex`:

```shex
PREFIX : <http://example.org/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:Calendar { ( :start xsd:date ; :end xsd:date )* }
:Price { :amount TOTALDIGITS 5 }
```

```sh
$ rudof convert -m shex -x shacl -r turtle -s calendar.shex
Error: Conversion error: Conversion error from 'shex' to 'shacl' with input format 'shexc' and output format 'turtle': The model has no conversion to SHACL: http://example.org/Calendar has the triple expression (http://example.org/start http://www.w3.org/2001/XMLSchema#date 1 ; http://example.org/end http://www.w3.org/2001/XMLSchema#date 1) 0..*, because the numbers of values of its properties depend on each other; http://example.org/Price has the facet TOTALDIGITS 5
```

rudof also reports an error in these cases:

- The result would be too big, for example for `( :p A ; :q B ){0,100}`.
- A shape refers to itself in a `NOT`, or in an `EXTRA` or repeated predicate that needs `sh:qualifiedMaxCount`. rudof does not validate such a shapes graph.

`EXTRA` accepts the values of a predicate that satisfy none of its constraints. It has no effect on a predicate without constraints. For example, this is `contact.shex`. A person has one contact that is an IRI, and can have contacts that are not IRIs:

```shex
PREFIX : <http://example.org/>

:Person EXTRA :contact {
  :contact IRI
}
```

```sh
$ rudof convert -m shex -x shacl -r turtle -s contact.shex
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix : <http://example.org/> .
:Person a sh:NodeShape ;
	sh:property _:b0 .
_:b0 sh:qualifiedMinCount 1 ;
	sh:path :contact ;
	sh:qualifiedValueShape _:b1 ;
	a sh:PropertyShape ;
	sh:qualifiedMaxCount 1 .
_:b1 sh:nodeKind sh:IRI ;
	a sh:NodeShape .
```

#### Inverse triple constraints

A constraint with `^` is about the incoming triples of a node. In SHACL, it has a path with `sh:inversePath`. For example, this is `team.shex`. A team has a name, and one or two members:

```shex
PREFIX : <http://example.org/>

:Team CLOSED {
  :name LITERAL ;
  ^:memberOf IRI {1,2}
}
```

```sh
$ rudof convert -m shex -x shacl -r turtle -s team.shex
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix : <http://example.org/> .
:Team a sh:NodeShape ;
	sh:closed true ;
	sh:property _:b0 , _:b1 .
_:b2 sh:inversePath :memberOf .
_:b0 sh:maxCount 1 ;
	sh:path :name ;
	a sh:PropertyShape ;
	sh:order 0 ;
	sh:nodeKind sh:Literal ;
	sh:minCount 1 .
_:b1 sh:maxCount 2 ;
	sh:path _:b2 ;
	a sh:PropertyShape ;
	sh:order 1 ;
	sh:nodeKind sh:IRI ;
	sh:minCount 1 .
```

All the incoming triples with the predicate must match a constraint, as in the ShEx validator of rudof. In both languages, `CLOSED` and `sh:closed` only apply to the outgoing triples. `EXTRA` has no effect on inverse constraints.

### From ShEx to UML

This command draws a schema as an SVG image. For a PNG image, use `-r png`:

```sh
rudof convert -s simple.shex -m shex -x uml -r svg -o simple.svg
```

To use Graphviz instead of PlantUML, add `--viz-engine graphviz`. See [Choosing a visualization engine](#choosing-a-visualization-engine).

To get an interactive diagram, use the `html` result format. Open the page in a web browser, and drag the classes with the mouse:

```sh
rudof convert -s simple.shex -m shex -x uml -r html -o simple.html
```

The default library is D3. Add `--viz-engine cytoscape` or `--viz-engine jointjs` to use another one. See [Interactive diagrams](#interactive-diagrams).

The diagram is similar to a UML class diagram. For example, this is the schema `company.shex`:

```shex
prefix : <http://example.org/>
prefix foaf: <http://xmlns.com/foaf/0.1/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>

start = @:Person

:Person EXTRA rdf:type {
  rdf:type [ foaf:Person ] ;
  foaf:name xsd:string ;
  foaf:knows @:Person * ;
  :worksFor @:Company ?
}

:Company CLOSED {
  :name xsd:string ;
  :id xsd:string OR xsd:integer ;
  :employee @:Employee +
}

:Employee @:Person AND { :salary xsd:decimal } AND { :ssn . }

:Contact @:Person OR @:Company

:NotEmployee NOT @:Employee

:User EXTENDS @:Person {
  :code IRI
}
```

This command draws the diagram:

```sh
rudof convert -s company.shex -m shex -x uml -r svg --viz-engine graphviz -o company.svg
```

![The diagram of the schema](../assets/img/uml_company.svg)

| Schema | Diagram |
| --- | --- |
| A shape | A class. A shape without a label is a box without a title. |
| `CLOSED`, `EXTRA` and the target classes | The first lines of the class |
| A property | A line with the property, the constraint on its values and its cardinality |
| A property whose values have another shape | An arrow to the box of the shape |
| `AND`, `OR` or `NOT` | A node with a line to each operand |
| A small expression without shapes, such as `xsd:string OR xsd:integer` | Text in the box |
| `EXTENDS` | A generalization: an arrow with a triangle |
| A constraint about the node itself | A line of the class |
| A small choice or group of properties | A line such as `( :code . \| :id xsd:integer )` |
| Another choice or group of properties | A node `ONE OF` or `EACH OF` with a line to each member |
| An inverse property | A name with the prefix `^` |
| A SHACL property path | A name such as `:venue/:country` |
| The reifiers of a line, if they are small and have no shapes | Text after the cardinality, such as `{\| :source IRI \|} +` |
| Other reifiers | A node `{\| \|}` in the arrow of the property, with a dashed line to each reifier |
| A constraint on a triple term | Text such as `<<( IRI :knows . )>>` |
| A part of a triple term that has a shape | `.` in the text, and a line `subject`, `predicate` or `object` to the box of the shape |
| A property of the non-asserted triples | A name with the prefix `NONASSERTED`. If it is an arrow, the line is dashed |
| `sh:uniqueLang`, `sh:equals`, `sh:lessThan` and similar constraints | Text after the cardinality, such as `lessThan=:end` |
| The start shape | The text `start` with an arrow to the shape |
| A reference to a shape that the schema does not have | A class with a dashed border |

[Convert schemas with RDF 1.2](../guides/convert-rdf12.md#uml) has a diagram with reifiers, non-asserted triples and triple terms.

An expression with more than four operands is not small. It has nodes. The [`[shex2uml]`](../references/config.md#shex2uml--shex--umlplantuml-conversion) table of the configuration file changes this limit. With `collapse_expressions = false`, every operator is a node.

The same table has the shapes and the colors of the operators. For example, this file changes the node of `OR` and the color of the keywords:

```toml
[shex2uml]
keyword_color = "green"

[shex2uml.or]
shape = "ellipse"
background_color = "#6A3D9A"
```

To see the text of the diagram, use `-r plantuml`. For example, this is the CoShaMo model `team.yaml`:

```yaml
prefixes:
  ex: http://example.org/
  xsd: http://www.w3.org/2001/XMLSchema#
shapes:
  ex:Agent:
    properties:
      ex:name: { datatype: xsd:string, minLength: 1 }
  ex:Person:
    extends: ex:Agent
    properties:
      ex:email: { datatype: xsd:string, card: 1..3 }
      ex:member: { or: [{ shape: ex:Person }, { shape: ex:Team }], card: 0..* }
      ex:address: { shape: { properties: { ex:street: { datatype: xsd:string } } } }
  ex:Team:
    expressions:
      - { oneOf: [{ ex:code: {} }, { ex:id: { datatype: xsd:integer } }] }
```

```sh
$ rudof convert -m coshamo -s team.yaml -x uml -r plantuml
@startuml
' prefix ex: <http://example.org/>
' prefix xsd: <http://www.w3.org/2001/XMLSchema#>
allowmixing
hide empty members
top to bottom direction
hide circles
skinparam hyperlinkColor black
skinparam hyperlinkUnderline false
skinparam shadowing true
skinparam class {
 BorderColor Black
 BackgroundColor LightBlue
 ArrowColor Black
}
<style>
.untitled {
BackGroundColor LightBlue
LineColor Black
}
.or {
BackGroundColor #E97132
LineColor #7F350F
FontColor White
}
</style>
hide stereotype
class "ex:Agent" as 1 [[http://example.org/Agent ex:Agent]] {
[[http://example.org/name ex:name]] [[http://www.w3.org/2001/XMLSchema#string xsd:string]] <color:#1F5F9F>AND</color> minLength=1
}
class "ex:Person" as 2 [[http://example.org/Person ex:Person]] {
[[http://example.org/email ex:email]] [[http://www.w3.org/2001/XMLSchema#string xsd:string]] 1-3
}
storage "OR" <<or>> as 4
rectangle 5 <<untitled>> [
[[http://example.org/street ex:street]] [[http://www.w3.org/2001/XMLSchema#string xsd:string]]
]
class "ex:Team" as 3 [[http://example.org/Team ex:Team]] {
{field} ( [[http://example.org/code ex:code]] . | [[http://example.org/id ex:id]] [[http://www.w3.org/2001/XMLSchema#integer xsd:integer]] )
}
2 -|> 1
4 -- 2
4 -- 3
2 --> "*" 4 : [[http://example.org/member ex:member]]
2 --> 5 : [[http://example.org/address ex:address]]
@enduml
```

If the schema is already loaded and you do not need DCTAP or SHACL input, `rudof shex -r svg` or `-r png` gives the same diagram more directly. See [shex: ShEx visualization](./shex.md#shex-visualization-uml-diagrams).

### From ShEx to HTML

`-x html` writes one HTML page for each shape, and an index page. The conversion needs these things:

- An output folder that exists. Give it with `--target-folder` (`-t`).
- A folder with the templates of the pages. Give it with `--templates-folder` (`-e`).
- PlantUML, for the diagram of each page. See [Prerequisites](#prerequisites).

The repository has [default templates](https://github.com/rudof-project/rudof/tree/master/shapes_converter/default_templates). Download the two files to a folder:

```sh
mkdir templates
curl -o templates/index.html https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/shapes_converter/default_templates/index.html
curl -o templates/shape.html https://raw.githubusercontent.com/rudof-project/rudof/refs/heads/master/shapes_converter/default_templates/shape.html
```

These commands write the pages of the [schema `people.shex`](#from-shex-to-shacl) to the folder `people_html`:

```sh
mkdir people_html
rudof convert -m shex -s people.shex -x html -t people_html -e templates
```

The start page is `people_html/index.html`.

To change the pages, edit the templates. They use the syntax of the [MiniJinja](https://docs.rs/minijinja/latest/minijinja/index.html) template engine.

## From UML

rudof can read the PlantUML text of its UML diagrams. Thus you can change a diagram and then convert it to a schema. You can also write a diagram by hand. For example, this is `library.puml`:

```text
@startuml
' prefix ex: <http://example.org/>
' prefix xsd: <http://www.w3.org/2001/XMLSchema#>
allowmixing
hide circles

label start
class "ex:Book" as book {
CLOSED
ex:title xsd:string
ex:pages xsd:integer ?
}
class "ex:Person" as person {
ex:name xsd:string
}
class "ex:Company" as company {
ex:name xsd:string
}
storage "OR" as or

start --> book
book --> "+" or : ex:author
or -- person
or -- company
@enduml
```

This command converts it to ShEx:

```sh
$ rudof convert -m uml -s library.puml -x shex
prefix ex: <http://example.org/>
prefix xsd: <http://www.w3.org/2001/XMLSchema#>
start = @ex:Book
ex:Book CLOSED {
    ex:title xsd:string;
    ex:pages xsd:integer ?;
    ex:author @ex:Company OR @ex:Person +
}
ex:Person { ex:name xsd:string }
ex:Company { ex:name xsd:string }
```

The table of [From ShEx to UML](#from-shex-to-uml) also applies to this direction. These rules are important in a diagram that you write by hand:

- Each prefix needs a comment such as `' prefix ex: <http://example.org/>`.
- PlantUML does not accept `:` in a name, so write each title in quotes with a short name: `class "ex:Book" as book`.
- The text of a box, not its shape, selects the operator: `AND`, `OR`, `NOT`, `ONE OF` or `EACH OF`.
- Use `--` between an operator and its operands, `-->` for a property, and `-|>` for `EXTENDS`.
- An arrow with reifiers has two parts: `a -- r : ex:p` and `r --> "*" b`, where `r` is a node with the title `{| |}`. The cardinality is on the second part. Each other line from `r` goes to a reifier, such as `r -- "+" c`.
- The colors, the positions and the dashes have no effect on the schema. A non-asserted property needs the word `NONASSERTED`.

The schema has the same constraints as the schema of the diagram, but it can have another order. In a shape, the lines of the box are before the links, because a diagram does not show the order between them. The diagrams do not have annotations, so the result does not have them.

rudof reads only the parts of PlantUML that it writes. Other lines give an error, for example `actor User`. rudof does not read a schema from `svg`, `png` or `html` files.

## Options

```text
$ rudof convert --help
Arguments for the `convert` command

Usage: rudof convert [OPTIONS] --input-mode <MODE> --source-file <INPUT> --export-mode <MODE>

Options:
  -m, --input-mode <MODE>          Input mode [possible values: shacl, shex, dctap, coshamo, rdf-config, uml]
  -s, --source-file <INPUT>        Source file name (URI, file or - for stdin)
  -f, --format <FORMAT>            Input file format [default: shexc for shex, turtle for shacl, csv for dctap, yaml for coshamo and rdf-config, plantuml for uml] [possible values: csv, shexc, shexj, turtle, xlsx, yaml, plantuml]
  -b, --base <IRI>                 Base IRI (used to resolve relative IRIs)
  -r, --result-format <FORMAT>     Result format [default: default] [possible values: default, internal, json, shexc, shexj, turtle, plantuml, html, svg, png, yaml, csv]
      --viz-engine <ENGINE>        Visualization engine: plantuml or graphviz for svg and png, d3, cytoscape or jointjs for html [default: plantuml for svg and png, d3 for html] [possible values: plantuml, graphviz, d3, cytoscape, jointjs]
  -t, --target-folder <FOLDER>     Target folder
  -e, --templates-folder <FOLDER>  Templates folder
  -l, --shape-label <LABEL>        shape label (default = START)
      --reader-mode <MODE>         RDF Reader mode [default: strict] [possible values: lax, strict]
  -x, --export-mode <MODE>         Result mode for conversion [possible values: sparql, shex, uml, html, shacl, shapemap, coshamo, dctap, rdf-config]
      --shapemap <INPUT>           ShapeMap that becomes the targets of the SHACL shapes, from shex to shacl (URI, file or - for stdin)
      --show-time <SHOW_TIME>      Show processing time [possible values: true, false]
  -c, --config-file <FILE>         Config file name
  -o, --output-file <FILE>         Output file name, default = terminal
      --force-overwrite            Force overwrite to output file if it already exists
  -h, --help                       Print help
```

## See also

- [Convert schemas with RDF 1.2](../guides/convert-rdf12.md): triple terms, reifiers and base directions.
- [`rudof compare`](./compare.md): compare two schemas.
- [`rudof shex`](./shex.md): show a ShEx schema and convert between its formats.
- [`rudof shacl`](./shacl.md): show SHACL shapes and convert between RDF formats.

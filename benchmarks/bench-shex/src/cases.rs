//! The generated cases of the suite.
//!
//! Every case is built in Rust from the fixed base [`BASE`], so the suite reads no files and the
//! instruction count does not depend on the machine. A benchmark is named
//! `<stage>/<family>/<variant>`. CodSpeed keeps the history of a benchmark by its name, so do not
//! rename a family or a variant without a reason.
//!
//! A family whose cost grows with a parameter runs at two sizes, `n` and `4n`. The variant names
//! carry `n` and `4n`, not the number, so the history survives a change of `n`.

use std::fmt::Write;

/// The base IRI of every schema, data graph and shapemap.
pub const BASE: &str = "http://example.org/";

const SCHEMA_PREFIXES: &str = "PREFIX ex: <http://example.org/>\nPREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\n\n";
const DATA_PREFIXES: &str =
    "@prefix ex: <http://example.org/> .\n@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\n";

/// The sizes of the families that do not scale. They keep each iteration at a few milliseconds
/// natively, but they are large enough that the mechanism costs more than the fixed work.
const VALUES: usize = 32;
const ALTERNATIVES: usize = 8;
const EXTRAS: usize = 8;

/// The result that every focus node of a case must have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expected {
    Conformant,
    NonConformant,
}

impl Expected {
    const ALL: [Expected; 2] = [Expected::Conformant, Expected::NonConformant];

    fn tag(self) -> &'static str {
        match self {
            Expected::Conformant => "conformant",
            Expected::NonConformant => "nonconformant",
        }
    }

    fn conforms(self) -> bool {
        self == Expected::Conformant
    }
}

/// One of the two sizes of a family that scales.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    N,
    FourN,
}

impl Size {
    const ALL: [Size; 2] = [Size::N, Size::FourN];

    fn of(self, n: usize) -> usize {
        match self {
            Size::N => n,
            Size::FourN => 4 * n,
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Size::N => "n",
            Size::FourN => "4n",
        }
    }
}

/// The inputs of a validation case.
pub struct Inputs {
    pub schema: String,
    pub data: String,
    pub shapemap: String,
    /// How many focus nodes the shapemap selects.
    pub focus_nodes: usize,
}

type Generator = fn(usize, Expected) -> Inputs;

/// A family of cases: one mechanism of the engine.
struct Family {
    name: &'static str,
    generate: Generator,
    /// `n` for a family that scales, or `None` for a family with one size.
    n: Option<usize>,
    /// Also measure `parse`, `compile` and `validator_init` on the schema of this family.
    schema_stages: bool,
}

const FAMILIES: &[Family] = &[
    // Node constraints
    family("datatype", datatype, None, false),
    family("pattern", pattern, None, false),
    family("valueset", valueset, Some(64), true),
    family("nodekind", nodekind, None, false),
    // Triple expressions
    family("eachof", eachof, Some(16), true),
    family("oneof", oneof, None, false),
    family("cardinality", cardinality, Some(32), false),
    family("extra", extra, None, false),
    family("closed", closed, None, false),
    // References and recursion
    family("chain", chain, Some(4), true),
    family("mutual", mutual, None, false),
    family("not", not, None, false),
    // Shape operators
    family("and", and, None, false),
    family("or", or, None, false),
    family("extends", extends, Some(4), true),
    // Many focus nodes
    family("focus", focus, Some(16), false),
];

const fn family(name: &'static str, generate: Generator, n: Option<usize>, schema_stages: bool) -> Family {
    Family {
        name,
        generate,
        n,
        schema_stages,
    }
}

/// A case of the `validate` stage.
pub struct ValidateCase {
    /// `<family>/<variant>`, without the stage.
    pub id: String,
    pub expected: Expected,
    pub inputs: Inputs,
}

/// A case of the `parse`, `compile` and `validator_init` stages.
pub struct SchemaCase {
    /// `<family>/<variant>`, without the stage.
    pub id: String,
    pub schema: String,
}

/// Every case of the `validate` stage, in a fixed order.
pub fn validate_cases() -> Vec<ValidateCase> {
    let mut cases = Vec::new();
    for family in FAMILIES {
        for (size, suffix) in sizes(family) {
            for expected in Expected::ALL {
                cases.push(ValidateCase {
                    id: format!("{}/{}{suffix}", family.name, expected.tag()),
                    expected,
                    inputs: (family.generate)(size, expected),
                });
            }
        }
    }
    cases
}

/// Every case of the schema stages, in a fixed order.
pub fn schema_cases() -> Vec<SchemaCase> {
    let mut cases = Vec::new();
    for family in FAMILIES.iter().filter(|f| f.schema_stages) {
        for size in Size::ALL {
            let n = size.of(family.n.expect("a family with schema stages scales"));
            cases.push(SchemaCase {
                id: format!("{}/{}", family.name, size.tag()),
                schema: (family.generate)(n, Expected::Conformant).schema,
            });
        }
    }
    cases
}

/// The sizes of a family, with the suffix of the variant name.
fn sizes(family: &Family) -> Vec<(usize, String)> {
    match family.n {
        None => vec![(1, String::new())],
        Some(n) => Size::ALL.iter().map(|s| (s.of(n), format!("_{}", s.tag()))).collect(),
    }
}

fn schema(body: &str) -> String {
    format!("{SCHEMA_PREFIXES}{body}")
}

fn data(body: &str) -> String {
    format!("{DATA_PREFIXES}{body}")
}

fn one_node(node: &str, shape: &str) -> String {
    format!("<{BASE}{node}>@<{BASE}{shape}>")
}

fn inputs(schema_body: &str, data_body: &str, shapemap: String, focus_nodes: usize) -> Inputs {
    Inputs {
        schema: schema(schema_body),
        data: data(data_body),
        shapemap,
        focus_nodes,
    }
}

/// Datatypes with numeric and length facets. The non-conformant node has one integer out of
/// range, the last one.
fn datatype(_: usize, expected: Expected) -> Inputs {
    let schema = "ex:S {\n  ex:int xsd:integer MININCLUSIVE 0 MAXEXCLUSIVE 1000 * ;\n  \
                  ex:str xsd:string MINLENGTH 3 MAXLENGTH 20 * ;\n  \
                  ex:dec xsd:decimal MININCLUSIVE 0.5 MAXINCLUSIVE 99.5 *\n}\n";
    let mut data = String::from("ex:s");
    for i in 0..VALUES {
        let int = if i + 1 == VALUES && !expected.conforms() {
            1000
        } else {
            i * 7
        };
        write!(data, "\n  ex:int {int} ; ex:str \"value {i}\" ; ex:dec {}.25 ;", i + 1).unwrap();
    }
    data.pop();
    data.push_str(".\n");
    inputs(schema, &data, one_node("s", "S"), 1)
}

/// A regular expression on strings. The non-conformant node has one string that does not match,
/// the last one.
fn pattern(_: usize, expected: Expected) -> Inputs {
    let schema = "ex:S { ex:code xsd:string /^[A-Z]{3}-[0-9]{4}(-[a-z]+)?$/ * }\n";
    let codes: Vec<String> = (0..VALUES)
        .map(|i| {
            if i + 1 == VALUES && !expected.conforms() {
                format!("\"abc-{i:04}\"")
            } else {
                format!("\"ABC-{i:04}-x\"")
            }
        })
        .collect();
    let data = format!("ex:s ex:code {} .\n", codes.join(", "));
    inputs(schema, &data, one_node("s", "S"), 1)
}

/// A value set of `n` IRIs. The conformant node has the last value, so a linear search visits all
/// of them. The non-conformant node has a value that is not in the set.
fn valueset(n: usize, expected: Expected) -> Inputs {
    let values: Vec<String> = (0..n).map(|i| format!("ex:v{i}")).collect();
    let schema = format!("ex:S {{ ex:color [ {} ] }}\n", values.join(" "));
    let value = if expected.conforms() {
        format!("ex:v{}", n - 1)
    } else {
        "ex:other".to_owned()
    };
    let data = format!("ex:s ex:color {value} .\n");
    inputs(&schema, &data, one_node("s", "S"), 1)
}

/// The node kinds. The non-conformant node has one literal where an IRI must be, the last one.
fn nodekind(_: usize, expected: Expected) -> Inputs {
    let schema = "ex:S { ex:iri IRI * ; ex:lit LITERAL * ; ex:bnode BNODE * ; ex:nonlit NONLITERAL * }\n";
    let mut data = String::from("ex:s");
    for i in 0..VALUES {
        let iri = if i + 1 == VALUES && !expected.conforms() {
            format!("\"i{i}\"")
        } else {
            format!("ex:i{i}")
        };
        write!(
            data,
            "\n  ex:iri {iri} ; ex:lit \"l{i}\" ; ex:bnode _:b{i} ; ex:nonlit ex:n{i} ;"
        )
        .unwrap();
    }
    data.pop();
    data.push_str(".\n");
    inputs(schema, &data, one_node("s", "S"), 1)
}

/// An `EachOf` of `n` triple constraints. The non-conformant node has a string for the last one.
fn eachof(n: usize, expected: Expected) -> Inputs {
    let constraints: Vec<String> = (0..n).map(|i| format!("ex:p{i} xsd:integer")).collect();
    let schema = format!("ex:S {{\n  {}\n}}\n", constraints.join(" ;\n  "));
    let values: Vec<String> = (0..n)
        .map(|i| {
            if i + 1 == n && !expected.conforms() {
                format!("ex:p{i} \"{i}\"")
            } else {
                format!("ex:p{i} {i}")
            }
        })
        .collect();
    let data = format!("ex:s\n  {} .\n", values.join(" ;\n  "));
    inputs(&schema, &data, one_node("s", "S"), 1)
}

/// A `OneOf` of several alternatives, each an `EachOf` of two triple constraints. The conformant
/// node matches the last alternative. The non-conformant node matches half of it, so the engine
/// tries every alternative and rejects them all.
fn oneof(_: usize, expected: Expected) -> Inputs {
    let alternatives: Vec<String> = (0..ALTERNATIVES)
        .map(|i| format!("(ex:a{i} xsd:integer ; ex:b{i} xsd:string)"))
        .collect();
    let schema = format!("ex:S {{\n    {}\n}}\n", alternatives.join("\n  | "));
    let last = ALTERNATIVES - 1;
    let data = if expected.conforms() {
        format!("ex:s ex:a{last} 1 ; ex:b{last} \"b\" .\n")
    } else {
        format!("ex:s ex:a{last} 1 ; ex:b{last} 2 .\n")
    };
    inputs(&schema, &data, one_node("s", "S"), 1)
}

/// One triple constraint with cardinality `{n}`. The conformant node has `n` values, the
/// non-conformant node has `n + 1`.
fn cardinality(n: usize, expected: Expected) -> Inputs {
    let schema = format!("ex:S {{ ex:p xsd:integer {{{n}}} }}\n");
    let count = if expected.conforms() { n } else { n + 1 };
    let values: Vec<String> = (0..count).map(|i| i.to_string()).collect();
    let data = format!("ex:s ex:p {} .\n", values.join(", "));
    inputs(&schema, &data, one_node("s", "S"), 1)
}

/// `EXTRA` on a predicate that two triple constraints repeat. The node also has other values for
/// that predicate, which the engine must assign to the `EXTRA` part. The non-conformant node lacks
/// the value of the second constraint.
fn extra(_: usize, expected: Expected) -> Inputs {
    let schema = "ex:S EXTRA ex:p { ex:p [ ex:a ] ; ex:p [ ex:b ] ; ex:q xsd:integer }\n";
    let mut values: Vec<String> = (0..EXTRAS).map(|i| format!("ex:x{i}")).collect();
    values.push("ex:a".to_owned());
    if expected.conforms() {
        values.push("ex:b".to_owned());
    }
    let data = format!("ex:s ex:q 1 ; ex:p {} .\n", values.join(", "));
    inputs(schema, &data, one_node("s", "S"), 1)
}

/// A `CLOSED` shape. The non-conformant node has one more predicate.
fn closed(_: usize, expected: Expected) -> Inputs {
    let constraints: Vec<String> = (0..VALUES).map(|i| format!("ex:p{i} xsd:integer")).collect();
    let schema = format!("ex:S CLOSED {{\n  {}\n}}\n", constraints.join(" ;\n  "));
    let mut values: Vec<String> = (0..VALUES).map(|i| format!("ex:p{i} {i}")).collect();
    if !expected.conforms() {
        values.push("ex:other 0".to_owned());
    }
    let data = format!("ex:s\n  {} .\n", values.join(" ;\n  "));
    inputs(&schema, &data, one_node("s", "S"), 1)
}

/// The chain of issue #730, with `n` steps: every `Path_i` is `@Node_i AND { ex:next @Path_i+1 }`,
/// so the head node walks the whole chain. The data has three more chains that the focus node does
/// not reach. In the non-conformant chain, the last step has another lab.
fn chain(n: usize, expected: Expected) -> Inputs {
    const ACTIVITIES: usize = 4;
    const DISTRACTORS: usize = 3;

    let mut schema = String::new();
    for i in 0..n {
        let next = if i + 1 < n {
            format!("ex:next @ex:Path{} {{1}}", i + 1)
        } else {
            String::new()
        };
        writeln!(schema, "ex:Path{i} @ex:Node{i} AND {{ {next} }}").unwrap();
        writeln!(
            schema,
            "ex:Node{i} {{ ex:performedBy [ ex:lab ] ; ex:activity @ex:Activity{} + }}",
            i % ACTIVITIES
        )
        .unwrap();
    }
    for a in 0..ACTIVITIES {
        writeln!(schema, "ex:Activity{a} EXTRA a {{ a [ ex:ActivityType{a} ] }}").unwrap();
    }

    let mut data = String::new();
    for c in 0..=DISTRACTORS {
        for i in 0..n {
            let broken = c > 0 || (i + 1 == n && !expected.conforms());
            let lab = if broken { "ex:cleanroom" } else { "ex:lab" };
            writeln!(
                data,
                "ex:step{c}_{i} a ex:Step ; ex:performedBy {lab} ; ex:activity ex:act{c}_{i} ."
            )
            .unwrap();
            writeln!(data, "ex:act{c}_{i} a ex:ActivityType{}, ex:Activity .", i % ACTIVITIES).unwrap();
            if i + 1 < n {
                writeln!(data, "ex:step{c}_{i} ex:next ex:step{c}_{} .", i + 1).unwrap();
            }
        }
    }
    inputs(&schema, &data, one_node("step0_0", "Path0"), 1)
}

/// Two shapes that refer to each other, on a ring of nodes. The validation of the first node
/// depends on itself, so the engine must assume a typing and check it. In the non-conformant ring,
/// the last node has no name.
fn mutual(_: usize, expected: Expected) -> Inputs {
    let schema = "ex:A { ex:name xsd:string ; ex:next @ex:B }\nex:B { ex:age xsd:integer ; ex:next @ex:A }\n";
    let mut data = String::new();
    for i in 0..VALUES {
        let next = (i + 1) % VALUES;
        let fact = if i % 2 == 0 {
            if i + 2 == VALUES && !expected.conforms() {
                String::new()
            } else {
                format!("ex:name \"n{i}\" ; ")
            }
        } else {
            format!("ex:age {i} ; ")
        };
        writeln!(data, "ex:r{i} {fact}ex:next ex:r{next} .").unwrap();
    }
    inputs(schema, &data, one_node("r0", "A"), 1)
}

/// `NOT` on a referenced shape. The non-conformant node has one item that matches the negated
/// shape, the last one.
fn not(_: usize, expected: Expected) -> Inputs {
    let schema = "ex:S { ex:item @ex:Safe * }\nex:Safe NOT @ex:Bad\nex:Bad { ex:flag [ true ] }\n";
    let mut data = String::new();
    for i in 0..VALUES {
        let flag = i + 1 == VALUES && !expected.conforms();
        writeln!(data, "ex:s ex:item ex:i{i} .\nex:i{i} ex:flag {flag} .").unwrap();
    }
    inputs(schema, &data, one_node("s", "S"), 1)
}

/// An `AND` of several shapes. The non-conformant node fails the last one.
fn and(_: usize, expected: Expected) -> Inputs {
    operator(
        " AND ",
        |i| format!("ex:C{i} {{ ex:p{i} xsd:integer }}"),
        |last, conforms| {
            let mut data = String::from("ex:s");
            for i in 0..=last {
                if i == last && !conforms {
                    write!(data, " ex:p{i} \"x\" ;").unwrap();
                } else {
                    write!(data, " ex:p{i} {i} ;").unwrap();
                }
            }
            data.pop();
            data.push_str(".\n");
            data
        },
        expected,
    )
}

/// An `OR` of several shapes. The conformant node matches the last one, the non-conformant node
/// matches none.
fn or(_: usize, expected: Expected) -> Inputs {
    operator(
        " OR ",
        |i| format!("ex:C{i} {{ ex:kind [ ex:K{i} ] }}"),
        |last, conforms| {
            let kind = if conforms {
                format!("ex:K{last}")
            } else {
                "ex:Other".to_owned()
            };
            format!("ex:s ex:kind {kind} .\n")
        },
        expected,
    )
}

fn operator(
    op: &str,
    shape: impl Fn(usize) -> String,
    node: impl Fn(usize, bool) -> String,
    expected: Expected,
) -> Inputs {
    let refs: Vec<String> = (0..ALTERNATIVES).map(|i| format!("@ex:C{i}")).collect();
    let mut schema = format!("ex:S {}\n", refs.join(op));
    for i in 0..ALTERNATIVES {
        writeln!(schema, "{}", shape(i)).unwrap();
    }
    let data = node(ALTERNATIVES - 1, expected.conforms());
    inputs(&schema, &data, one_node("s", "S"), 1)
}

/// A hierarchy of `n` shapes, each one `EXTENDS` the one before. The node is validated against the
/// last one, so it needs the properties of all of them. The non-conformant node has a string for
/// the property of the root.
fn extends(n: usize, expected: Expected) -> Inputs {
    let mut schema = String::from("ex:S0 { ex:p0 xsd:integer }\n");
    for i in 1..n {
        writeln!(schema, "ex:S{i} EXTENDS @ex:S{} {{ ex:p{i} xsd:integer }}", i - 1).unwrap();
    }
    let values: Vec<String> = (0..n)
        .map(|i| {
            if i == 0 && !expected.conforms() {
                "ex:p0 \"x\"".to_owned()
            } else {
                format!("ex:p{i} {i}")
            }
        })
        .collect();
    let data = format!("ex:s {} .\n", values.join(" ; "));
    inputs(&schema, &data, one_node("s", &format!("S{}", n - 1)), 1)
}

/// `n` focus nodes, selected with `{FOCUS a ex:Person}`. Every non-conformant node has a string
/// for its age.
fn focus(n: usize, expected: Expected) -> Inputs {
    let schema = "ex:Person { ex:name xsd:string ; ex:age xsd:integer ; ex:knows IRI * }\n";
    let mut data = String::new();
    for i in 0..n {
        let age = if expected.conforms() {
            format!("{}", i % 90)
        } else {
            format!("\"{}\"", i % 90)
        };
        writeln!(
            data,
            "ex:person{i} a ex:Person ; ex:name \"P{i}\" ; ex:age {age} ; ex:knows ex:person{} .",
            (i + 1) % n
        )
        .unwrap();
    }
    inputs(schema, &data, format!("{{FOCUS a <{BASE}Person>}}@<{BASE}Person>"), n)
}

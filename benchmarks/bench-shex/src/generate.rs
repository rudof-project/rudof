//! Synthetic cases whose size is a parameter, to see how the cost grows.
//!
//! Every generator returns ShExC, Turtle and a compact shapemap with absolute IRIs, so the base
//! IRI of [`Generated::base`] only matters for the parser API.

use std::fmt::Write;

const EX: &str = "http://example.org/ex#";
const PX: &str = "http://example.org/project-x#";

/// The inputs of one synthetic case.
pub struct Generated {
    pub family: &'static str,
    pub size: usize,
    pub schema: String,
    pub data: String,
    pub shapemap: String,
}

impl Generated {
    pub const BASE: &'static str = "http://example.org/";

    pub fn id(&self) -> String {
        format!("{}/{}", self.family, self.size)
    }
}

/// Chain of `n` shapes, as in issue #730: every `path_i` shape is `@node_i AND { next_step
/// @path_{i+1} }`, so validating the head node walks the whole chain. The data has the chain and
/// three distractor chains that are not reached from the focus node.
pub fn chain(n: usize) -> Generated {
    assert!(n > 0, "a chain needs at least one step");
    const ACTIVITIES: usize = 4;
    const DISTRACTORS: usize = 3;

    let mut schema = format!("PREFIX ex: <{EX}>\nPREFIX p: <{PX}>\n\n");
    for i in 0..n {
        let next = if i + 1 < n {
            format!("p:next_step @ex:path_{} {{1}}", i + 1)
        } else {
            String::new()
        };
        writeln!(schema, "ex:path_{i} @ex:node_{i} AND {{ {next} }}").unwrap();
        writeln!(
            schema,
            "ex:node_{i} {{ p:performedBy [ p:energy_lab ] ; p:activityPerformed @ex:activity_{}_Shape + }}",
            i % ACTIVITIES
        )
        .unwrap();
    }
    for a in 0..ACTIVITIES {
        // EXTRA lets the activity carry other types, as in the original corpus.
        writeln!(schema, "ex:activity_{a}_Shape EXTRA a {{ a [ p:activity_{a} ] }}").unwrap();
    }

    let mut data = format!("@prefix p: <{PX}> .\n\n");
    for chain in 0..=DISTRACTORS {
        // Chain 0 conforms. The distractors use another lab and so they do not.
        let lab = if chain == 0 { "energy_lab" } else { "cleanroom" };
        for i in 0..n {
            let activity = i % ACTIVITIES;
            writeln!(
                data,
                "p:exp_{chain}_{i} a p:DataWorkflowStep ; p:performedBy p:{lab} ; p:activityPerformed p:act_{chain}_{i} ."
            )
            .unwrap();
            writeln!(data, "p:act_{chain}_{i} a p:activity_{activity}, p:Activity .").unwrap();
            if i + 1 < n {
                writeln!(data, "p:exp_{chain}_{i} p:next_step p:exp_{chain}_{} .", i + 1).unwrap();
            }
        }
    }

    Generated {
        family: "chain",
        size: n,
        schema,
        data,
        shapemap: format!("<{PX}exp_0_0>@<{EX}path_0>"),
    }
}

/// `n` focus nodes for the same shape, selected with a type pattern. Measures data size.
pub fn wide(n: usize) -> Generated {
    let schema = format!(
        "PREFIX ex: <{EX}>\nPREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\n\n\
         ex:Person {{ ex:name xsd:string ; ex:age xsd:integer ? ; ex:address @ex:Address }}\n\
         ex:Address {{ ex:city xsd:string ; ex:zip xsd:string ? }}\n"
    );
    let mut data = format!("@prefix ex: <{EX}> .\n\n");
    for i in 0..n {
        writeln!(
            data,
            "ex:person_{i} a ex:Person ; ex:name \"Person {i}\" ; ex:age {} ; ex:address ex:address_{i} .",
            i % 100
        )
        .unwrap();
        writeln!(data, "ex:address_{i} ex:city \"City {}\" ; ex:zip \"{i:05}\" .", i % 50).unwrap();
    }
    Generated {
        family: "wide",
        size: n,
        schema,
        data,
        shapemap: format!("{{FOCUS a <{EX}Person>}}@<{EX}Person>"),
    }
}

/// One shape with `n` triple constraints and one node that has all of them. Measures the width of
/// a triple expression.
pub fn fanout(n: usize) -> Generated {
    let constraints: Vec<String> = (0..n).map(|i| format!("ex:p{i} xsd:integer")).collect();
    let schema = format!(
        "PREFIX ex: <{EX}>\nPREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\n\nex:S {{\n  {}\n}}\n",
        constraints.join(" ;\n  ")
    );
    let mut data = format!("@prefix ex: <{EX}> .\n\nex:s");
    for i in 0..n {
        let sep = if i + 1 < n { " ;" } else { " ." };
        write!(data, "\n  ex:p{i} {i}{sep}").unwrap();
    }
    data.push('\n');
    Generated {
        family: "fanout",
        size: n,
        schema,
        data,
        shapemap: format!("<{EX}s>@<{EX}S>"),
    }
}

/// A value set of `n` IRIs. The node uses the last value, so a linear search visits all of them.
pub fn valueset(n: usize) -> Generated {
    assert!(n > 0, "a value set needs at least one value");
    let values: Vec<String> = (0..n).map(|i| format!("ex:c{i}")).collect();
    let schema = format!("PREFIX ex: <{EX}>\n\nex:S {{ ex:color [ {} ] }}\n", values.join(" "));
    let data = format!("@prefix ex: <{EX}> .\n\nex:s ex:color ex:c{} .\n", n - 1);
    Generated {
        family: "valueset",
        size: n,
        schema,
        data,
        shapemap: format!("<{EX}s>@<{EX}S>"),
    }
}

/// One triple constraint with cardinality `{0,n}` and a node with `n` values for it.
pub fn cardinality(n: usize) -> Generated {
    let schema = format!(
        "PREFIX ex: <{EX}>\nPREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\n\nex:S {{ ex:p xsd:integer {{0,{n}}} }}\n"
    );
    let values: Vec<String> = (0..n).map(|i| i.to_string()).collect();
    let data = format!("@prefix ex: <{EX}> .\n\nex:s ex:p {} .\n", values.join(", "));
    Generated {
        family: "cardinality",
        size: n,
        schema,
        data,
        shapemap: format!("<{EX}s>@<{EX}S>"),
    }
}

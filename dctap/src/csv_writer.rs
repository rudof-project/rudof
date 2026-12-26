use crate::{BasicNodeType, DCTap, NodeType, TapConfig, TapError, TapShape, TapStatement, Value, ValueConstraint};
use csv::WriterBuilder;
use itertools::Itertools;
use std::io;

impl DCTap {
    /// Writes the profile as CSV, with the 12 columns of DCTAP. It also has the column `extendsID`,
    /// which is not in DCTAP, if a shape extends another one.
    ///
    /// The delimiters and the quote come from the configuration.
    pub fn write_csv<W: io::Write>(&self, writer: W, config: &TapConfig) -> Result<(), TapError> {
        let mut csv = WriterBuilder::new()
            .delimiter(config.delimiter() as u8)
            .quote(config.quote() as u8)
            .from_writer(writer);
        let has_extends = self.shapes().any(TapShape::has_extends);
        let write = |csv: &mut csv::Writer<W>, row: Row| {
            let extends = has_extends.then_some(row.extends);
            csv.write_record(row.shape.into_iter().chain(extends).chain(row.statement))
        };
        write(&mut csv, Row::header())?;
        for shape in self.shapes() {
            let mut statements = shape.statements().peekable();
            if statements.peek().is_none() {
                write(&mut csv, Row::new(shape, true, None, config))?;
            }
            for (i, statement) in statements.enumerate() {
                write(&mut csv, Row::new(shape, i == 0, Some(statement), config))?;
            }
        }
        csv.flush().map_err(csv::Error::from)?;
        Ok(())
    }
}

#[derive(Default)]
struct Row {
    shape: [String; 2],
    extends: String,
    statement: [String; 10],
}

impl Row {
    fn header() -> Self {
        Row {
            shape: ["shapeID", "shapeLabel"].map(str::to_owned),
            extends: "extendsID".to_owned(),
            statement: [
                "propertyID",
                "propertyLabel",
                "mandatory",
                "repeatable",
                "valueNodeType",
                "valueDataType",
                "valueConstraint",
                "valueConstraintType",
                "valueShape",
                "note",
            ]
            .map(str::to_owned),
        }
    }

    /// Only the first row of a shape has its label and the shapes that it extends.
    fn new(shape: &TapShape, is_first: bool, statement: Option<&TapStatement>, config: &TapConfig) -> Self {
        let id = shape.shape_id().map(|id| id.to_string()).unwrap_or_default();
        let label = shape.shape_label().filter(|_| is_first).unwrap_or_default();
        let extends = shape.extends().filter(|_| is_first).map(|e| e.str()).join(" ");
        Row {
            shape: [id, label],
            extends,
            statement: statement.map(|s| show_statement(s, config)).unwrap_or_default(),
        }
    }
}

fn show_statement(statement: &TapStatement, config: &TapConfig) -> [String; 10] {
    let boolean = |value: Option<bool>| match value {
        Some(true) => "TRUE".to_owned(),
        Some(false) => "FALSE".to_owned(),
        None => String::new(),
    };
    let (constraint, constraint_type) = match statement.value_constraint() {
        Some(constraint) => show_constraint(constraint, config),
        None => (String::new(), ""),
    };
    [
        statement.property_id().to_string(),
        statement.property_label().clone().unwrap_or_default(),
        boolean(statement.mandatory()),
        boolean(statement.repeatable()),
        statement.value_nodetype().map(show_node_type).unwrap_or_default(),
        statement.value_datatype().iter().join(" "),
        constraint,
        constraint_type.to_owned(),
        statement.value_shape().map(|s| s.to_string()).unwrap_or_default(),
        statement.note().unwrap_or_default().to_owned(),
    ]
}

fn show_node_type(node_type: &NodeType) -> String {
    let node_types = match node_type {
        NodeType::Basic(node_type) => std::slice::from_ref(node_type),
        NodeType::Or(node_types) => node_types,
    };
    let names = node_types.iter().map(|node_type| match node_type {
        BasicNodeType::Iri => "IRI",
        BasicNodeType::BNode => "bnode",
        BasicNodeType::Literal => "literal",
    });
    names.unique().join(" ")
}

fn show_constraint(constraint: &ValueConstraint, config: &TapConfig) -> (String, &'static str) {
    let delimiter = config.picklist_delimiter().to_string();
    match constraint {
        ValueConstraint::PickList(values) => {
            let values = values.iter().map(|value| match value {
                Value::Iri(iri) => format!("<{iri}>"),
                Value::Str(text) => text.clone(),
            });
            (values.collect::<Vec<_>>().join(&delimiter), "picklist")
        },
        ValueConstraint::Pattern(pattern) => (pattern.clone(), "pattern"),
        ValueConstraint::IRIStem(stems) => (stems.join(&delimiter), "IRIstem"),
        ValueConstraint::LanguageTag(tags) => (tags.join(&delimiter), "languageTag"),
        ValueConstraint::MinLength(n) => (n.to_string(), "minLength"),
        ValueConstraint::MaxLength(n) => (n.to_string(), "maxLength"),
        ValueConstraint::MinInclusive(n) => (n.to_string(), "minInclusive"),
        ValueConstraint::MinExclusive(n) => (n.to_string(), "minExclusive"),
        ValueConstraint::MaxInclusive(n) => (n.to_string(), "maxInclusive"),
        ValueConstraint::MaxExclusive(n) => (n.to_string(), "maxExclusive"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(csv: &str) -> DCTap {
        DCTap::from_reader(csv.as_bytes(), &TapConfig::default()).unwrap()
    }

    fn write(tap: &DCTap) -> String {
        let mut csv = Vec::new();
        tap.write_csv(&mut csv, &TapConfig::default()).unwrap();
        String::from_utf8(csv).unwrap()
    }

    #[test]
    fn a_written_profile_is_the_same() {
        let csv = "\
shapeID,shapeLabel,propertyID,propertyLabel,mandatory,repeatable,valueNodeType,valueDataType,valueConstraint,valueConstraintType,valueShape,note
:Book,Book,dct:title,Title,TRUE,FALSE,literal,rdf:langString,en|es,languageTag,,\"Short, please\"
:Book,,dct:creator,,FALSE,TRUE,IRI bnode,,,,:Author :Group,
:Book,,:state,,TRUE,FALSE,literal,xsd:string,new|used,picklist,,
:Book,,:isbn,,FALSE,FALSE,,xsd:string xsd:integer,^\\d{13}$,pattern,,
:Book,,:pages,,FALSE,FALSE,,xsd:integer,1,minInclusive,,
:Book,,:weight,,FALSE,FALSE,,xsd:decimal,2.5,maxExclusive,,
:Book,,:code,,FALSE,FALSE,,,4,maxLength,,
:Book,,:subject,,FALSE,TRUE,IRI,,http://a.example/|ex:,IRIstem,,
:Author,,,,,,,,,,,
:Group,,,,,,,,,,,
";
        assert_eq!(write(&read(csv)), csv);
    }

    #[test]
    fn extends_has_a_column_if_it_is_used() {
        let csv = "\
shapeID,shapeLabel,extendsID,propertyID,propertyLabel,mandatory,repeatable,valueNodeType,valueDataType,valueConstraint,valueConstraintType,valueShape,note
A,,,p,,,,,,,,,
B,,A C,q,,,,,,,,,
";
        let written = write(&read(csv));
        assert_eq!(written.replace("FALSE", ""), csv);
    }

    #[test]
    fn the_delimiters_can_change() {
        let config = TapConfig::default().with_delimiter(';').with_picklist_delimiter('/');
        let csv = "shapeID;propertyID;valueConstraint\nA;p;x/y\n";
        let tap = DCTap::from_reader(csv.as_bytes(), &config).unwrap();
        let mut written = Vec::new();
        tap.write_csv(&mut written, &config).unwrap();
        assert!(String::from_utf8(written).unwrap().contains(";x/y;picklist;"));
    }
}

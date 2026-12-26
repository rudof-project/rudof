use crate::reader_range::ReaderRange;
use crate::tap_error::Result;
use crate::{
    BasicNodeType, DatatypeId, NodeType, Number, PlaceholderResolver, PropertyId, ShapeId, TapConfig, TapError,
    TapReaderState, TapReaderWarning, TapShape, TapStatement, Value, ValueConstraint, ValueConstraintType,
};
use csv::{Position, Reader as CsvReader, StringRecord};
use std::io::{self};
use tracing::trace;

enum StringRecordReader<R> {
    CsvReader(CsvReader<R>),
    RangeReader(ReaderRange<R>),
}

impl<R: io::Read> StringRecordReader<R> {
    pub fn new_csv_reader(reader: CsvReader<R>) -> StringRecordReader<R> {
        StringRecordReader::CsvReader(reader)
    }

    pub fn new_range_reader(range: ReaderRange<R>) -> StringRecordReader<R> {
        StringRecordReader::RangeReader(range)
    }

    pub fn read_record(&mut self, record: &mut StringRecord) -> Result<bool> {
        match self {
            StringRecordReader::CsvReader(reader) => {
                let b = reader.read_record(record)?;
                Ok(b)
            },
            StringRecordReader::RangeReader(reader_range) => {
                if let Some(rcd) = reader_range.next_record() {
                    *record = rcd;
                    Ok(true)
                } else {
                    Ok(false)
                }
            },
        }
    }

    pub fn position(&mut self) -> &Position {
        match self {
            StringRecordReader::CsvReader(reader) => reader.position(),
            StringRecordReader::RangeReader(range) => range.position(),
        }
    }
}

pub struct TapReader<R> {
    reader: StringRecordReader<R>,
    state: TapReaderState,
    config: TapConfig,
}

impl<R: io::Read> TapReader<R> {
    pub fn new_csv_reader(reader: CsvReader<R>, state: TapReaderState, config: &TapConfig) -> Self {
        TapReader {
            reader: StringRecordReader::new_csv_reader(reader),
            state,
            config: config.clone(),
        }
    }

    pub fn new_range_reader(reader: ReaderRange<R>, state: TapReaderState, config: &TapConfig) -> Self {
        TapReader {
            reader: StringRecordReader::new_range_reader(reader),
            state,
            config: config.clone(),
        }
    }

    pub fn shapes(&mut self) -> ShapesIter<'_, R> {
        ShapesIter::new(self)
    }

    pub fn warnings(&self) -> impl Iterator<Item = &TapReaderWarning> {
        self.state.warnings()
    }

    pub fn has_warnings(&self) -> bool {
        self.state.has_warnings()
    }

    pub fn read_shape(&mut self) -> Result<bool> {
        // Skip completely empty records before starting a new shape
        let (record, pos) = loop {
            match self.next_record()? {
                None => return Ok(false),
                Some((record, pos)) => {
                    self.reset_next_record();
                    if !is_empty_record(&record) {
                        break (record, pos);
                    }
                },
            }
        };
        let maybe_shape_id = self.get_shape_id(&record, pos.line())?;
        if let Some(shape_id) = &maybe_shape_id {
            self.state.current_shape().set_shape_id(shape_id);
            self.state.current_shape().set_start_line(pos.line());
            self.state.current_shape().reset_extends()
        }
        self.read_shape_label(&record)?;
        self.read_extends_id(&record, pos.line());
        self.read_extends_label(&record, &pos);
        let maybe_statement = self.record2statement(&record, &pos)?;
        if let Some(statement) = maybe_statement {
            self.state.current_shape().add_statement(statement);
        }
        while let Some((record, pos)) = self.next_record_with_id(&maybe_shape_id)? {
            let maybe_statement = self.record2statement(&record, &pos)?;
            if let Some(statement) = maybe_statement {
                self.state.current_shape().add_statement(statement);
            }
        }
        Ok(true)
    }

    fn next_record(&mut self) -> Result<Option<(StringRecord, Position)>> {
        if let Some((rcd, pos)) = &self.state.get_cached_next_record() {
            Ok(Some(((*rcd).clone(), (*pos).clone())))
        } else {
            let mut record = StringRecord::new();
            let pos = self.reader.position().clone();
            if self.reader.read_record(&mut record)? {
                Ok(Some((record, pos.clone())))
            } else {
                Ok(None)
            }
        }
    }

    fn next_record_with_id(&mut self, shape_id: &Option<ShapeId>) -> Result<Option<(StringRecord, Position)>> {
        let mut record = StringRecord::new();
        let pos = self.position().clone();
        if self.reader.read_record(&mut record)? {
            let new_shape_id = &mut self.get_shape_id(&record, pos.line())?;
            let c: Option<ShapeId> = new_shape_id.clone();
            if same_shape_id(shape_id, c) {
                Ok(Some((record, pos)))
            } else {
                self.set_next_record(&record, &pos);
                Ok(None)
            }
        } else {
            Ok(None)
        }
    }

    fn set_next_record(&mut self, rcd: &StringRecord, pos: &Position) -> &mut Self {
        self.state.set_next_record(rcd, pos);
        self
    }

    fn reset_next_record(&mut self) -> &mut Self {
        self.state.reset_next_record();
        self
    }

    fn get_shape_id(&mut self, rcd: &StringRecord, line: u64) -> Result<Option<ShapeId>> {
        if let Some(str) = self.state.headers().shape_id(rcd) {
            let shape_id = ShapeId::new(str.trim(), line);
            Ok(Some(shape_id))
        } else {
            Ok(None)
        }
    }

    fn get_shape_label(&mut self, rcd: &StringRecord) -> Result<Option<String>> {
        if let Some(str) = self.state.headers().shape_label(rcd) {
            Ok(Some(str.trim().to_owned()))
        } else {
            Ok(None)
        }
    }

    fn read_shape_label(&mut self, rcd: &StringRecord) -> Result<()> {
        if let Some(shapelabel) = self.get_shape_label(rcd)? {
            self.state.current_shape().set_shape_label(shapelabel.as_str());
        };
        Ok(())
    }

    fn get_property_id(&mut self, rcd: &StringRecord, pos: &Position) -> Option<PropertyId> {
        if let Some(str) = self.state.headers().property_id(rcd) {
            if str.is_empty() {
                if let Some(str_label) = self.state.headers().property_label(rcd) {
                    if str_label.is_empty() {
                        // TODO!, there is a property label and an empty property id
                        // Generate new property based on property label?
                        // If we don't do nothing here, it generates from empty_property_placeholder
                        trace!("Empty property id and empty property label at line {}", pos.line());
                        self.state
                            .add_warning(TapReaderWarning::EmptyProperty { line: pos.line() });
                        None
                    } else {
                        trace!(
                            "Empty property id with property label {str_label} at line {}",
                            pos.line()
                        );
                        if let Some(placeholder) = self.config.empty_property_placeholder().cloned() {
                            self.generate_property_id("", &placeholder, pos)
                        } else {
                            None
                        }
                    }
                } else {
                    /* Empty property id and no property label header */
                    self.state
                        .add_warning(TapReaderWarning::EmptyProperty { line: pos.line() });
                    None
                }
            } else if let Some(placeholder) = self.config.get_property_placeholder(&str).cloned() {
                self.generate_property_id(str.as_str().trim(), &placeholder, pos)
            } else {
                let property_id = PropertyId::new(str.trim(), pos.line());
                Some(property_id)
            }
        } else {
            None
        }
    }

    fn generate_property_id(
        &mut self,
        value: &str,
        placeholder: &PlaceholderResolver,
        pos: &Position,
    ) -> Option<PropertyId> {
        let id = self.state.placeholder_id(value);
        let generated = placeholder.generate(id);
        Some(PropertyId::new(generated.as_str(), pos.line()))
    }

    fn record2statement(&mut self, rcd: &StringRecord, pos: &Position) -> Result<Option<TapStatement>> {
        if let Some(property_id) = self.get_property_id(rcd, pos) {
            let mut statement = TapStatement::new(property_id).with_source_line_number(pos.line());
            self.read_property_label(&mut statement, rcd);
            self.read_mandatory(&mut statement, rcd, pos)?;
            self.read_repeatable(&mut statement, rcd, pos)?;
            self.read_value_nodetype(&mut statement, rcd, pos)?;
            self.read_value_datatype(&mut statement, rcd, pos);
            self.read_value_shape(&mut statement, rcd, pos.line());
            self.read_value_constraint(&mut statement, rcd, pos)?;
            self.read_note(&mut statement, rcd);
            Ok(Some(statement))
        } else {
            Ok(None)
        }
    }

    fn read_property_label(&self, statement: &mut TapStatement, rcd: &StringRecord) {
        if let Some(str) = self.state.headers().property_label(rcd)
            && let Some(clean_str) = strip_whitespace(&str)
        {
            let without_new_line = str::replace(clean_str, "\n", " ");
            statement.set_property_label(without_new_line.as_str());
        }
    }

    fn read_note(&self, statement: &mut TapStatement, rcd: &StringRecord) {
        if let Some(str) = self.state.headers().note(rcd)
            && !str.is_empty()
        {
            statement.set_note(&str);
        }
    }

    fn read_extends_id(&mut self, rcd: &StringRecord, line: u64) {
        if let Some(str) = self.state.headers().extends_id(rcd)
            && let Some(clean_str) = strip_whitespace(&str)
        {
            for str in get_strs(clean_str) {
                let shape_id = ShapeId::new(str, line);
                self.state.current_shape().add_extends_id(&shape_id, line);
            }
        }
    }

    fn read_extends_label(&mut self, rcd: &StringRecord, pos: &Position) {
        if let Some(str) = self.state.headers().extends_label(rcd)
            && !str.is_empty()
        {
            match self.state.current_shape().add_extends_label(&str, pos.line()) {
                Ok(()) => (),
                Err(warning) => self.state.add_warning(warning),
            }
        }
    }

    fn read_value_datatype(&self, statement: &mut TapStatement, rcd: &StringRecord, pos: &Position) {
        if let Some(str) = self.state.headers().value_datatype(rcd)
            && let Some(clean_str) = strip_whitespace(&str)
        {
            let datatypes: Vec<DatatypeId> = get_strs(clean_str).map(|s| DatatypeId::new(s, pos.line())).collect();
            statement.set_value_datatype(&datatypes);
        }
    }

    fn read_value_nodetype(&self, statement: &mut TapStatement, rcd: &StringRecord, pos: &Position) -> Result<()> {
        if let Some(str) = self.state.headers().value_nodetype(rcd) {
            let mut current_node_type: Option<NodeType> = None;
            for str in get_strs(&str) {
                let next_node_type = parse_node_type(str, pos)?;
                match &mut current_node_type {
                    Some(node_type) => current_node_type = Some(node_type.merge_node_type(&next_node_type)),
                    None => current_node_type = Some(next_node_type),
                }
            }
            if let Some(node_type) = current_node_type {
                statement.set_value_nodetype(&node_type);
                Ok(())
            } else {
                Ok(())
            }
        } else {
            Ok(())
        }
    }

    fn read_value_shape(&self, statement: &mut TapStatement, rcd: &StringRecord, line: u64) {
        if let Some(str) = self.state.headers().value_shape(rcd)
            && let Some(clean_str) = strip_whitespace(&str)
        {
            let shape_id = ShapeId::new(clean_str, line);
            statement.set_value_shape(&shape_id);
        }
    }

    fn read_value_constraint(
        &mut self,
        statement: &mut TapStatement,
        rcd: &StringRecord,
        pos: &Position,
    ) -> Result<()> {
        if let Some(str) = self.state.headers().value_constraint(rcd)
            && let Some(clean_str) = strip_whitespace(&str)
        {
            let delimiter = self.config.picklist_delimiter();
            let invalid = |error: String| TapError::InvalidValueConstraint {
                error,
                pos: pos.clone(),
            };
            let number = || clean_str.parse::<Number>().map_err(invalid);
            let length = || {
                let length = clean_str.parse::<usize>();
                length.map_err(|e| invalid(format!("{clean_str} is not a length: {e}")))
            };
            // Neither IRIs nor language tags have spaces
            let names = || {
                let names = clean_str.split(|c: char| c == delimiter || c.is_whitespace());
                names.filter(|name| !name.is_empty()).map(str::to_owned).collect()
            };
            let value_constraint = match self.read_value_constraint_type(rcd, pos)? {
                ValueConstraintType::PickList => ValueConstraint::picklist(parse_values(clean_str, delimiter)),
                ValueConstraintType::Pattern => ValueConstraint::pattern(str.as_str()),
                ValueConstraintType::IRIStem => ValueConstraint::IRIStem(names()),
                ValueConstraintType::LanguageTag => ValueConstraint::LanguageTag(names()),
                ValueConstraintType::MinLength => ValueConstraint::MinLength(length()?),
                ValueConstraintType::MaxLength => ValueConstraint::MaxLength(length()?),
                ValueConstraintType::MinInclusive => ValueConstraint::MinInclusive(number()?),
                ValueConstraintType::MinExclusive => ValueConstraint::MinExclusive(number()?),
                ValueConstraintType::MaxInclusive => ValueConstraint::MaxInclusive(number()?),
                ValueConstraintType::MaxExclusive => ValueConstraint::MaxExclusive(number()?),
                ValueConstraintType::Unknown { value, line } => {
                    self.state
                        .add_warning(TapReaderWarning::UnknownValueConstraintType { value, line });
                    return Ok(());
                },
            };
            statement.set_value_constraint(&value_constraint);
        };
        Ok(())
    }

    fn read_value_constraint_type(&self, rcd: &StringRecord, pos: &Position) -> Result<ValueConstraintType> {
        if let Some(str) = self.state.headers().value_constraint_type(rcd) {
            if let Some(clean_str) = strip_whitespace(&str) {
                match clean_str.to_uppercase().as_str() {
                    "PICKLIST" => Ok(ValueConstraintType::PickList),
                    "PATTERN" => Ok(ValueConstraintType::Pattern),
                    "LANGUAGETAG" => Ok(ValueConstraintType::LanguageTag),
                    "IRISTEM" => Ok(ValueConstraintType::IRIStem),
                    "MINLENGTH" => Ok(ValueConstraintType::MinLength),
                    "MAXLENGTH" => Ok(ValueConstraintType::MaxLength),
                    "MININCLUSIVE" => Ok(ValueConstraintType::MinInclusive),
                    "MINEXCLUSIVE" => Ok(ValueConstraintType::MinExclusive),
                    "MAXINCLUSIVE" => Ok(ValueConstraintType::MaxInclusive),
                    "MAXEXCLUSIVE" => Ok(ValueConstraintType::MaxExclusive),
                    _ => {
                        trace!("UnexpectedValueConstraintType: {str}");
                        Ok(ValueConstraintType::Unknown {
                            value: str.clone(),
                            line: pos.line(),
                        })
                    },
                }
            } else {
                Ok(ValueConstraintType::default())
            }
        } else {
            Ok(ValueConstraintType::default())
        }
    }

    fn read_mandatory(&self, statement: &mut TapStatement, rcd: &StringRecord, pos: &Position) -> Result<()> {
        if let Some(str) = self.state.headers().mandatory(rcd) {
            let mandatory = parse_boolean(&str, "mandatory", pos)?;
            statement.set_mandatory(mandatory);
        };
        Ok(())
    }

    fn read_repeatable(&self, statement: &mut TapStatement, rcd: &StringRecord, pos: &Position) -> Result<()> {
        if let Some(str) = self.state.headers().repeatable(rcd) {
            let repeatable = parse_boolean(&str, "repeatable", pos)?;
            statement.set_repeatable(repeatable);
        };
        Ok(())
    }

    fn position(&mut self) -> &Position {
        self.reader.position()
    }
}

/*fn is_empty(str: &Option<ShapeId>) -> bool {
    match str {
        None => true,
        Some(s) if s.is_empty() => true,
        _ => false,
    }
}*/

fn is_empty_record(record: &StringRecord) -> bool {
    record.iter().all(|field| field.trim().is_empty())
}

fn parse_node_type(str: &str, pos: &Position) -> Result<NodeType> {
    match str.to_uppercase().as_str() {
        "URI" | "IRI" => Ok(NodeType::Basic(BasicNodeType::Iri)),
        "BNODE" => Ok(NodeType::Basic(BasicNodeType::BNode)),
        "LITERAL" => Ok(NodeType::Basic(BasicNodeType::Literal)),
        _ => Err(TapError::UnexpectedNodeType {
            str: str.to_owned(),
            pos: pos.clone(),
        }),
    }
}

fn same_shape_id(shape_id: &Option<ShapeId>, new_shape_id: Option<ShapeId>) -> bool {
    match (shape_id, &new_shape_id) {
        (None | Some(_), None) => true,
        (Some(_), Some(s2)) if s2.str().is_empty() => true,
        (Some(s1), Some(s2)) => s1.str() == s2.str(),
        (None, Some(_)) => false,
    }
}

fn parse_boolean(str: &str, field: &str, pos: &Position) -> Result<bool> {
    match str.trim().to_uppercase().as_str() {
        "" | "NO" | "FALSE" | "0" => Ok(false),
        "YES" | "TRUE" | "1" => Ok(true),
        _ => Err(TapError::ShouldBeBoolean {
            field: field.to_owned(),
            value: str.to_owned(),
            pos: pos.clone(),
        }),
    }
}

fn parse_values(str: &str, delimiter: char) -> Vec<Value> {
    str.split(delimiter)
        .filter_map(strip_whitespace)
        .map(Value::new)
        .collect()
}

fn strip_whitespace(str: &str) -> Option<&str> {
    let s = str.trim();
    if s.is_empty() { None } else { Some(s) }
}

fn get_strs(str: &str) -> impl Iterator<Item = &str> {
    str.split([' ']).filter(|&x| !x.is_empty())
}

/// A borrowed iterator over Shapes
///
/// The lifetime parameter `'r` refers to the lifetime of the underlying `TapReader`.
pub struct ShapesIter<'r, R: 'r> {
    reader: &'r mut TapReader<R>,
}

impl<'r, R: io::Read> ShapesIter<'r, R> {
    fn new(reader: &'r mut TapReader<R>) -> ShapesIter<'r, R> {
        ShapesIter { reader }
    }

    /// Return a mutable reference to the underlying `TapReader`.
    pub fn _reader_mut(&mut self) -> &mut TapReader<R> {
        self.reader
    }
}

impl<R: io::Read> Iterator for ShapesIter<'_, R> {
    type Item = Result<TapShape>;

    fn next(&mut self) -> Option<Result<TapShape>> {
        match self.reader.read_shape() {
            Err(err) => Some(Err(err)),
            Ok(true) => Some(Ok(self.reader.state.current_shape().clone())),
            Ok(false) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{TapReaderBuilder, TapShape};

    use super::*;
    use tracing_test::traced_test;

    #[test]
    fn test_read_value_constraint_type() {
        let data = "shapeId,propertyId,valueConstraint,valueConstraintType\n";
        let tap_reader = TapReaderBuilder::from_reader(data.as_bytes(), &TapConfig::default()).unwrap();
        let pos = Position::new();
        let cases = [
            ("picklist", ValueConstraintType::PickList),
            ("Pattern", ValueConstraintType::Pattern),
            ("languageTag", ValueConstraintType::LanguageTag),
            ("IRIstem", ValueConstraintType::IRIStem),
            ("minLength", ValueConstraintType::MinLength),
            ("maxLength", ValueConstraintType::MaxLength),
            ("minInclusive", ValueConstraintType::MinInclusive),
            ("minExclusive", ValueConstraintType::MinExclusive),
            ("maxInclusive", ValueConstraintType::MaxInclusive),
            ("maxExclusive", ValueConstraintType::MaxExclusive),
        ];
        for (str, expected) in cases {
            let rcd = StringRecord::from(vec!["S", "p", "1", str]);
            let found = tap_reader.read_value_constraint_type(&rcd, &pos).unwrap();
            assert_eq!(found, expected, "valueConstraintType `{str}`");
        }
    }

    #[test]
    fn test_simple() {
        let data = "\
shapeId,shapeLabel,propertyId,propertyLabel
Person,PersonLabel,knows,KnowsLabel";
        let mut tap_reader = TapReaderBuilder::from_reader(data.as_bytes(), &TapConfig::default()).unwrap();
        let mut expected_shape = TapShape::new(2);
        expected_shape.set_shape_id(&ShapeId::new("Person", 2));
        expected_shape.set_shape_label("PersonLabel");
        let mut statement = TapStatement::new(PropertyId::new("knows", 2)).with_source_line_number(2);
        statement.set_property_label("KnowsLabel");
        expected_shape.add_statement(statement);
        let next_shape = tap_reader.shapes().next().unwrap().unwrap();
        assert_eq!(next_shape, expected_shape);
    }

    #[test]
    fn test_emptyline() {
        let data = "\
shapeId,shapeLabel,propertyId,propertyLabel
Person,PersonLabel,knows,KnowsLabel

,,plays,PlaysLabel";
        let mut tap_reader = TapReaderBuilder::from_reader(data.as_bytes(), &TapConfig::default()).unwrap();
        let mut expected_shape = TapShape::new(2);
        expected_shape.set_shape_id(&ShapeId::new("Person", 2));
        expected_shape.set_shape_label("PersonLabel");
        let mut statement1 = TapStatement::new(PropertyId::new("knows", 2)).with_source_line_number(2);
        statement1.set_property_label("KnowsLabel");
        expected_shape.add_statement(statement1);
        let mut statement2 = TapStatement::new(PropertyId::new("plays", 3)).with_source_line_number(3);
        statement2.set_property_label("PlaysLabel");
        expected_shape.add_statement(statement2);
        let next_shape = tap_reader.shapes().next().unwrap().unwrap();
        assert_eq!(next_shape, expected_shape);
    }

    #[test]
    fn test_first_emptyline() {
        let data = "\
shapeId,shapeLabel,propertyId,propertyLabel
,,,,
Person,PersonLabel,knows,KnowsLabel
,,plays,PlaysLabel";
        let mut tap_reader = TapReaderBuilder::from_reader(data.as_bytes(), &TapConfig::default()).unwrap();
        let mut expected_shape = TapShape::new(3);
        expected_shape.set_shape_id(&ShapeId::new("Person", 3));
        expected_shape.set_shape_label("PersonLabel");
        let mut statement1 = TapStatement::new(PropertyId::new("knows", 3)).with_source_line_number(3);
        statement1.set_property_label("KnowsLabel");
        expected_shape.add_statement(statement1);
        let mut statement2 = TapStatement::new(PropertyId::new("plays", 4)).with_source_line_number(4);
        statement2.set_property_label("PlaysLabel");
        expected_shape.add_statement(statement2);
        let next_shape = tap_reader.shapes().next().unwrap().unwrap();
        assert_eq!(next_shape, expected_shape);
    }

    #[traced_test]
    #[test]
    fn test_2lines() {
        let data = "\
shapeId,shapeLabel,propertyId,propertyLabel
Person,PersonLabel,knows,KnowsLabel
,,name,NameLabel
";
        let mut tap_reader = TapReaderBuilder::from_reader(data.as_bytes(), &TapConfig::default()).unwrap();
        let mut expected_shape = TapShape::new(2);
        expected_shape.set_shape_id(&ShapeId::new("Person", 2));
        expected_shape.set_shape_label("PersonLabel");
        let mut statement = TapStatement::new(PropertyId::new("knows", 2)).with_source_line_number(2);
        statement.set_property_label("KnowsLabel");
        expected_shape.add_statement(statement);
        let mut statement = TapStatement::new(PropertyId::new("name", 3)).with_source_line_number(3);
        statement.set_property_label("NameLabel");
        expected_shape.add_statement(statement);
        let next_shape = tap_reader.shapes().next().unwrap().unwrap();
        assert_eq!(next_shape, expected_shape);
    }

    #[test]
    fn test_2shapes() {
        let data = "\
shapeId,shapeLabel,propertyId,propertyLabel
Person,PersonLabel,knows,KnowsLabel
,,name,NameLabel
Company,CompanyLabel,founder,FounderLabel
";
        let mut tap_reader = TapReaderBuilder::from_reader(data.as_bytes(), &TapConfig::default()).unwrap();
        let mut expected_shape1 = TapShape::new(2);
        expected_shape1.set_shape_id(&ShapeId::new("Person", 2));
        expected_shape1.set_shape_label("PersonLabel");
        let mut statement = TapStatement::new(PropertyId::new("knows", 2)).with_source_line_number(2);
        statement.set_property_label("KnowsLabel");
        expected_shape1.add_statement(statement);
        let mut statement = TapStatement::new(PropertyId::new("name", 3)).with_source_line_number(3);
        statement.set_property_label("NameLabel");
        expected_shape1.add_statement(statement);
        let next_shape1 = tap_reader.shapes().next().unwrap().unwrap();
        assert_eq!(next_shape1, expected_shape1);

        let mut expected_shape2 = TapShape::new(4);
        expected_shape2.set_shape_id(&ShapeId::new("Company", 4));
        expected_shape2.set_shape_label("CompanyLabel");
        let mut statement = TapStatement::new(PropertyId::new("founder", 4)).with_source_line_number(4);
        statement.set_property_label("FounderLabel");
        expected_shape2.add_statement(statement);
        let next_shape2 = tap_reader.shapes().next().unwrap().unwrap();
        assert_eq!(next_shape2, expected_shape2);
    }

    #[test]
    fn test_picklist() {
        let data = "\
shapeId,propertyId,valueConstraint,valueConstraintType
Person,gender,male female other,picklist
";
        let mut tap_reader =
            TapReaderBuilder::from_reader(data.as_bytes(), &TapConfig::default().with_picklist_delimiter(' ')).unwrap();
        let mut expected_shape1 = TapShape::new(2);
        expected_shape1.set_shape_id(&ShapeId::new("Person", 2));
        let mut statement = TapStatement::new(PropertyId::new("gender", 2)).with_source_line_number(2);
        let vc = ValueConstraint::picklist(vec![Value::new("male"), Value::new("female"), Value::new("other")]);
        statement.set_value_constraint(&vc);
        expected_shape1.add_statement(statement);
        let next_shape1 = tap_reader.shapes().next().unwrap().unwrap();
        assert_eq!(next_shape1, expected_shape1);
    }

    #[test]
    fn test_value_constraint() {
        let data = "\
shapeId,propertyId,valueConstraint
Person,gender,bibo:male bibo:female
";
        let mut tap_reader =
            TapReaderBuilder::from_reader(data.as_bytes(), &TapConfig::default().with_picklist_delimiter(' ')).unwrap();
        let mut expected_shape1 = TapShape::new(2);
        expected_shape1.set_shape_id(&ShapeId::new("Person", 2));
        let mut statement = TapStatement::new(PropertyId::new("gender", 2)).with_source_line_number(2);
        let vc = ValueConstraint::picklist(vec![Value::new("bibo:male"), Value::new("bibo:female")]);
        statement.set_value_constraint(&vc);
        expected_shape1.add_statement(statement);
        let next_shape1 = tap_reader.shapes().next().unwrap().unwrap();
        assert_eq!(next_shape1, expected_shape1);
    }

    #[test]
    fn invalid_value_constraints_are_errors() {
        for (value, constraint_type) in [("a", "minLength"), ("-1", "maxLength"), ("a", "minInclusive")] {
            let data =
                format!("shapeID,propertyID,valueConstraint,valueConstraintType\nS,p,{value},{constraint_type}\n");
            let mut tap_reader = TapReaderBuilder::from_reader(data.as_bytes(), &TapConfig::default()).unwrap();
            let result = tap_reader.shapes().next().unwrap();
            assert!(
                matches!(result, Err(TapError::InvalidValueConstraint { .. })),
                "{value} {constraint_type}: {result:?}"
            );
        }
    }

    #[test]
    fn unknown_value_constraint_types_are_warnings() {
        let data = "shapeID,propertyID,valueConstraint,valueConstraintType\nS,p,a,other\n";
        let mut tap_reader = TapReaderBuilder::from_reader(data.as_bytes(), &TapConfig::default()).unwrap();
        let shape = tap_reader.shapes().next().unwrap().unwrap();
        assert_eq!(shape.statements().next().unwrap().value_constraint(), &None);
        let warnings: Vec<_> = tap_reader.warnings().map(ToString::to_string).collect();
        assert!(warnings[0].contains("other at line"), "{warnings:?}");
    }

    #[test]
    fn test_value_datatype() {
        let data = "\
shapeId,propertyId,valueDatatype
Person,gender,xsd:string
";
        let mut tap_reader =
            TapReaderBuilder::from_reader(data.as_bytes(), &TapConfig::default().with_picklist_delimiter(' ')).unwrap();
        let mut expected_shape1 = TapShape::new(2);
        expected_shape1.set_shape_id(&ShapeId::new("Person", 2));
        let mut statement = TapStatement::new(PropertyId::new("gender", 2)).with_source_line_number(2);
        statement.set_value_datatype(&[DatatypeId::new("xsd:string", 2)]);
        expected_shape1.add_statement(statement);
        let next_shape1 = tap_reader.shapes().next().unwrap().unwrap();
        assert_eq!(next_shape1, expected_shape1);
    }

    #[test]
    fn test_value_datatype_2() {
        let data = "\
shapeId,propertyId,valueDatatype
Person,gender,xsd:string xsd:integer
";
        let mut tap_reader =
            TapReaderBuilder::from_reader(data.as_bytes(), &TapConfig::default().with_picklist_delimiter(' ')).unwrap();
        let mut expected_shape1 = TapShape::new(2);
        expected_shape1.set_shape_id(&ShapeId::new("Person", 2));
        let mut statement = TapStatement::new(PropertyId::new("gender", 2)).with_source_line_number(2);
        statement.set_value_datatype(&[DatatypeId::new("xsd:string", 2), DatatypeId::new("xsd:integer", 2)]);
        expected_shape1.add_statement(statement);
        let next_shape1 = tap_reader.shapes().next().unwrap().unwrap();
        assert_eq!(next_shape1, expected_shape1);
    }
}

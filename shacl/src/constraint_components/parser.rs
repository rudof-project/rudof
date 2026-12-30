use crate::ast::ASTComponent;
use crate::constraint_components::{ConstraintComponent, CustomConstraint, Parameter, SparqlValidator, Validators};
use crate::rdf::error::ShaclParserError;
use crate::rdf::parsers::{message, prefixes};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::{
    ApplyRdfParser, Field, RecordParser, SingleBoolPropertyParser, SingleStringPropertyParser,
    SortedValuesPropertyParser,
};
use rudof_rdf::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::vocabs::{RdfVocabulary, ShaclVocab};
use rudof_rdf::rdf_core::{FocusRDF, RDFError};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

/// The components that a shapes graph declares.
pub(crate) type Declared = Arc<[Arc<ConstraintComponent>]>;

fn error(msg: String) -> RDFError {
    RDFError::DefaultError { msg }
}

/// The declarations of the shapes graph, in the order of their IRIs.
///
/// A vocabulary can declare the components of SHACL Core, which rudof implements in Rust.
pub(crate) fn parse_constraint_components<RDF: FocusRDF>(rdf: &mut RDF) -> Result<Declared, ShaclParserError> {
    let class = RDF::iris_as_term(&ShaclVocab::sh_constraint_component());
    let nodes: HashSet<_> = rdf
        .shacl_instances_of(&class)
        .map_err(|e| ShaclParserError::TriplesLookupError(e.to_string()))?
        .collect();
    let mut components = BTreeMap::new();
    for node in nodes {
        let Object::Iri(iri) = RDF::subject_as_node(&node)? else {
            return Err(error(format!("The constraint component {node} must be an IRI")).into());
        };
        if !iri.as_str().starts_with(ShaclVocab::BASE) {
            rdf.set_focus(&node.into());
            components.insert(iri.clone(), Arc::new(component(iri).parse_focused(rdf)?));
        }
    }
    Ok(components.into_values().collect())
}

/// Parser of the constraints of the focus node that use `component`.
///
/// The properties are not fixed: they come from the declaration.
pub(crate) fn custom_constraints<RDF: FocusRDF>(
    component: Arc<ConstraintComponent>,
) -> impl RDFNodeParse<RDF, Output = Vec<ASTComponent>> {
    let fields = component.parameters.iter().map(|parameter| {
        if parameter.optional {
            Field::optional(parameter.path.clone())
        } else {
            Field::required(parameter.path.clone())
        }
    });
    RecordParser::new(fields.collect()).flat_map(move |record| match record {
        Some(record) => constraints::<RDF>(&component, record),
        None => Ok(Vec::new()),
    })
}

/// Each value of the only parameter is a constraint. If there are more parameters, their values
/// are one constraint.
fn constraints<RDF: FocusRDF>(
    component: &Arc<ConstraintComponent>,
    mut record: BTreeMap<IriS, Vec<RDF::Term>>,
) -> Result<Vec<ASTComponent>, RDFError> {
    let constraint = |arguments| {
        ASTComponent::Custom(CustomConstraint {
            component: component.clone(),
            arguments,
        })
    };
    if let [parameter] = component.parameters.as_slice() {
        let values = record.remove(&parameter.path).unwrap_or_default();
        return values
            .iter()
            .map(|value| Ok(constraint(vec![(parameter.clone(), RDF::term_as_object(value)?)])))
            .collect();
    }

    let mut arguments = Vec::new();
    for parameter in &component.parameters {
        match record.remove(&parameter.path).as_deref() {
            None => {},
            Some([value]) => arguments.push((parameter.clone(), RDF::term_as_object(value)?)),
            Some(_) => {
                return Err(error(format!(
                    "A shape has more than one value for the parameter {} of {}",
                    parameter.path, component.iri
                )));
            },
        }
    }
    Ok(vec![constraint(arguments)])
}

fn component<RDF: FocusRDF>(iri: IriS) -> impl RDFNodeParse<RDF, Output = ConstraintComponent> {
    parameters(iri.clone()).and(validators()).and(message().optional()).map(
        move |((parameters, validators), message)| ConstraintComponent {
            iri: iri.clone(),
            parameters,
            validators,
            message,
        },
    )
}

fn parameters<RDF: FocusRDF>(component: IriS) -> impl RDFNodeParse<RDF, Output = Vec<Parameter>> {
    let owner = component.clone();
    each(ShaclVocab::sh_parameter(), parameter(component)).flat_map(move |mut parameters: Vec<Parameter>| {
        parameters.sort_by(|a, b| (a.optional, &a.path).cmp(&(b.optional, &b.path)));
        if parameters.first().is_none_or(|parameter| parameter.optional) {
            return Err(error(format!("{owner} has no mandatory parameter")));
        }
        let mut names = HashSet::new();
        if let Some(repeated) = parameters.iter().find(|p| !names.insert(&p.name)) {
            let name = &repeated.name;
            return Err(error(format!("{owner} has two parameters with the name {name}")));
        }
        Ok(parameters)
    })
}

fn parameter<RDF: FocusRDF>(component: IriS) -> impl RDFNodeParse<RDF, Output = Parameter> {
    let owner = component.clone();
    let path = SortedValuesPropertyParser::new(ShaclVocab::sh_path()).flat_map(move |paths: Vec<RDF::Term>| {
        let paths: Vec<_> = paths.iter().map(RDF::term_as_object).collect::<Result<_, _>>()?;
        match paths.as_slice() {
            [Object::Iri(path)] => Ok(path.clone()),
            _ => Err(error(format!("A parameter of {owner} must have one IRI in sh:path"))),
        }
    });
    let optional = if_present(
        ShaclVocab::sh_optional(),
        SingleBoolPropertyParser::new(ShaclVocab::sh_optional()),
    );
    path.and(optional).flat_map(move |(path, optional)| {
        let name = local_name(&path);
        check_name(name).map_err(|reason| error(format!("The parameter {path} of {component}: {reason}")))?;
        Ok(Parameter {
            name: name.to_owned(),
            path,
            optional: optional.unwrap_or(false),
        })
    })
}

fn validators<RDF: FocusRDF>() -> impl RDFNodeParse<RDF, Output = Validators> {
    let first = |property: IriS, query: IriS| {
        each(property, validator(query)).map(|validators| validators.into_iter().flatten().next())
    };
    first(ShaclVocab::sh_node_validator(), ShaclVocab::sh_select())
        .and(first(ShaclVocab::sh_property_validator(), ShaclVocab::sh_select()))
        .and(first(ShaclVocab::sh_validator(), ShaclVocab::sh_ask()))
        .map(|((node, property), any)| Validators { node, property, any })
}

/// A validator, or `None` if it is in another language, such as JavaScript.
fn validator<RDF: FocusRDF>(query: IriS) -> impl RDFNodeParse<RDF, Output = Option<SparqlValidator>> {
    if_present(query.clone(), SingleStringPropertyParser::new(query))
        .and(prefixes())
        .and(message().optional())
        .map(|((query, prefixes), message)| {
            query.map(|query| SparqlValidator {
                query,
                prefixes: prefixes.clone(),
                message: message.clone(),
            })
        })
}

/// Applies `parser` to each value of `property`.
fn each<RDF, P>(property: IriS, parser: P) -> impl RDFNodeParse<RDF, Output = Vec<P::Output>>
where
    RDF: FocusRDF,
    P: RDFNodeParse<RDF>,
{
    ApplyRdfParser::new(move |rdf: &mut RDF| {
        let focus = rdf.get_focus_as_term()?.clone();
        let mut parsed = Vec::new();
        for value in SortedValuesPropertyParser::new(property.clone()).parse_focused(rdf)? {
            rdf.set_focus(&value);
            parsed.push(parser.parse_focused(rdf)?);
        }
        rdf.set_focus(&focus);
        Ok(parsed)
    })
}

/// Applies `parser` if the focus node has `property`. Its errors are not hidden, as in `optional`.
fn if_present<RDF, P>(property: IriS, parser: P) -> impl RDFNodeParse<RDF, Output = Option<P::Output>>
where
    RDF: FocusRDF,
    P: RDFNodeParse<RDF>,
{
    ApplyRdfParser::new(move |rdf: &mut RDF| {
        let values = SortedValuesPropertyParser::new(property.clone()).parse_focused(rdf)?;
        match values.as_slice() {
            [] => Ok(None),
            [_] => parser
                .parse_focused(rdf)
                .map(Some)
                .map_err(|e| error(format!("{property}: {e}"))),
            _ => Err(error(format!(
                "{} has more than one {property}",
                rdf.get_focus_as_term()?
            ))),
        }
    })
}

/// The longest `NCName` at the end of an IRI.
fn local_name(iri: &IriS) -> &str {
    let iri = iri.as_str();
    let is_name_char = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '\u{B7}');
    let tail = iri.rfind(|c| !is_name_char(c)).map_or(iri, |last| {
        let next = iri[last..].chars().next().map_or(0, char::len_utf8);
        &iri[last + next..]
    });
    tail.trim_start_matches(|c: char| !c.is_alphabetic() && c != '_')
}

fn check_name(name: &str) -> Result<(), String> {
    if matches!(name, "this" | "path" | "PATH" | "value" | "message" | "failure") {
        return Err(format!("the parameter name {name} is reserved"));
    }
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '\u{B7}')) {
        return Err(format!("{name} is not a valid name of a SPARQL variable"));
    }
    Ok(())
}

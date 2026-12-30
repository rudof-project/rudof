use crate::ast::ASTNodeExpr;
use crate::node_functions::{ArgKey, Arguments, FunctionKind, NodeFunction, Parameter};
use crate::rdf::error::ShaclParserError;
use crate::rdf::parsers::node_expr::{Neighs, argument_list, node_expr_from_term, single, to_object};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::ParseBudget;
use rudof_rdf::rdf_core::parser::rdf_node_parser::utils::term_to_int;
use rudof_rdf::rdf_core::term::literal::ConcreteLiteral;
use rudof_rdf::rdf_core::term::{Object, Triple};
use rudof_rdf::rdf_core::vocabs::{ShaclNodeExprVocab, ShaclVocab};
use rudof_rdf::rdf_core::{FocusRDF, RDFError};
use std::collections::{BTreeMap, HashSet};

/// A declaration of the shapes graph. The body is not parsed yet.
struct Declaration<T> {
    iri: IriS,
    kind: FunctionKind,
    parameters: Vec<Parameter>,
    body: T,
}

fn error(msg: String) -> RDFError {
    RDFError::DefaultError { msg }
}

/// The custom functions of the shapes graph.
pub(crate) fn parse_node_functions<RDF: FocusRDF>(
    rdf: &mut RDF,
    budget: &ParseBudget,
) -> Result<BTreeMap<IriS, NodeFunction<ASTNodeExpr>>, ShaclParserError> {
    let mut functions = BTreeMap::new();
    for declaration in declarations(rdf)? {
        let body = budget.spend(rdf, |rdf, steps| node_expr_from_term(&declaration.body, rdf, 0, steps))?;
        let function = NodeFunction {
            kind: declaration.kind,
            parameters: declaration.parameters,
            body,
        };
        functions.insert(declaration.iri, function);
    }
    Ok(functions)
}

/// A call to a custom function, such as `[ ex:f ( 1 2 ) ]` or `[ ex:key 1 ; ex:other 2 ]`.
///
/// The properties of a call are not fixed: they come from the declarations of the shapes graph.
pub(crate) fn function_call<RDF: FocusRDF>(
    neighs: &Neighs<RDF>,
    rdf: &mut RDF,
    term: &RDF::Term,
    depth: usize,
    steps: &mut usize,
) -> Result<Option<ASTNodeExpr>, RDFError> {
    let has = |iri: &IriS| neighs.contains_key(&RDF::IRI::from(iri.clone()));
    let mut called = declarations(rdf)?.into_iter().filter(|function| match function.kind {
        FunctionKind::List => has(&function.iri),
        FunctionKind::Named => function.parameters.iter().any(|p| p.key && has(&p.path)),
    });
    let Some(function) = called.next() else {
        return Ok(None);
    };
    if let Some(other) = called.next() {
        return Err(error(format!(
            "{term} is a call to {} and to {}",
            function.iri, other.iri
        )));
    }

    let arguments = match function.kind {
        FunctionKind::List => {
            if neighs.len() > 1 {
                return Err(error(format!(
                    "{term} is a call to {} with other properties",
                    function.iri
                )));
            }
            let Some(value) = single::<RDF>(neighs, &function.iri)? else {
                return Ok(None);
            };
            Arguments::List(argument_list(&value, rdf, depth, steps)?)
        },
        FunctionKind::Named => {
            let mut arguments = Vec::new();
            for parameter in function.parameters {
                if let Some(value) = single::<RDF>(neighs, &parameter.path)? {
                    arguments.push((parameter.path, node_expr_from_term(&value, rdf, depth, steps)?));
                }
            }
            Arguments::Named(arguments)
        },
    };
    Ok(Some(ASTNodeExpr::FunctionCall {
        function: function.iri,
        arguments,
    }))
}

/// `[ shnex:arg 0 ]` or `[ shnex:arg ex:parameter ]`.
pub(crate) fn arg<RDF: FocusRDF>(
    neighs: &Neighs<RDF>,
    _: &mut RDF,
    _: &RDF::Term,
    _: usize,
    _: &mut usize,
) -> Result<Option<ASTNodeExpr>, RDFError> {
    single::<RDF>(neighs, &ShaclNodeExprVocab::shnex_arg())?
        .map(|term| match to_object::<RDF>(&term)? {
            Object::Iri(iri) => Ok(ASTNodeExpr::Arg(ArgKey::Parameter(iri))),
            _ => Ok(ASTNodeExpr::Arg(ArgKey::Index(term_to_int::<RDF>(&term)?))),
        })
        .transpose()
}

/// The subjects of `sh:bodyExpression` that are functions, in the order of their IRIs. The
/// vocabularies declare the functions of the specification without it.
fn declarations<RDF: FocusRDF>(rdf: &RDF) -> Result<Vec<Declaration<RDF::Term>>, RDFError> {
    let mut bodies = BTreeMap::new();
    for (function, body) in with_predicate(rdf, &ShaclVocab::sh_body_expression())? {
        if bodies.insert(function.clone(), body).is_some() {
            return Err(error(format!("{function} has more than one sh:bodyExpression")));
        }
    }
    if bodies.is_empty() {
        return Ok(Vec::new());
    }

    let lists = instances(rdf, &ShaclVocab::sh_list_parameter_expression_function())?;
    let named = instances(rdf, &ShaclVocab::sh_named_parameter_expression_function())?;
    let mut declarations = Vec::new();
    let mut keys = HashSet::new();
    for (function, body) in bodies {
        let kind = match (lists.contains(&function), named.contains(&function)) {
            (true, false) => FunctionKind::List,
            (false, true) => FunctionKind::Named,
            (false, false) => continue,
            (true, true) => {
                return Err(error(format!("{function} has list parameters and named parameters")));
            },
        };
        let parameters = parameters(rdf, &function)?;
        if kind == FunctionKind::Named {
            if !parameters.iter().any(|parameter| parameter.key) {
                return Err(error(format!("{function} has no parameter with sh:keyParameter true")));
            }
            for parameter in parameters.iter().filter(|parameter| parameter.key) {
                if !keys.insert(parameter.path.clone()) {
                    let path = &parameter.path;
                    return Err(error(format!("{path} is a key parameter of more than one function")));
                }
            }
        }
        let Object::Iri(iri) = function else {
            return Err(error(format!("The function {function} must be an IRI")));
        };
        declarations.push(Declaration {
            iri,
            kind,
            parameters,
            body,
        });
    }
    Ok(declarations)
}

/// The `sh:parameter` values of a function, in the order of their paths.
fn parameters<RDF: FocusRDF>(rdf: &RDF, function: &Object) -> Result<Vec<Parameter>, RDFError> {
    let mut parameters = Vec::new();
    for parameter in objects(rdf, function, &ShaclVocab::sh_parameter())? {
        let paths = objects(rdf, &parameter, &ShaclVocab::sh_path())?;
        let [Object::Iri(path)] = paths.as_slice() else {
            return Err(error(format!("A parameter of {function} must have one IRI in sh:path")));
        };
        let flag = |property: &IriS| -> Result<bool, RDFError> {
            let values = objects(rdf, &parameter, property)?;
            Ok(values.contains(&Object::Literal(ConcreteLiteral::boolean(true))))
        };
        parameters.push(Parameter {
            path: path.clone(),
            key: flag(&ShaclVocab::sh_key_parameter())?,
            optional: flag(&ShaclVocab::sh_optional())?,
        });
    }
    parameters.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(parameters)
}

fn with_predicate<RDF: FocusRDF>(rdf: &RDF, predicate: &IriS) -> Result<Vec<(Object, RDF::Term)>, RDFError> {
    rdf.triples_with_predicate(&predicate.clone().into())
        .map_err(|e| error(e.to_string()))?
        .map(|triple| {
            let (subject, _, object) = triple.into_components();
            Ok((RDF::subject_as_node(&subject)?, object))
        })
        .collect()
}

fn objects<RDF: FocusRDF>(rdf: &RDF, subject: &Object, predicate: &IriS) -> Result<Vec<Object>, RDFError> {
    rdf.objects_for(&RDF::object_as_term(subject), &predicate.clone().into())?
        .iter()
        .map(|object| to_object::<RDF>(object))
        .collect()
}

fn instances<RDF: FocusRDF>(rdf: &RDF, class: &IriS) -> Result<HashSet<Object>, RDFError> {
    rdf.shacl_instances_of(&RDF::iris_as_term(class))
        .map_err(|e| error(e.to_string()))?
        .map(|subject| RDF::subject_as_node(&subject))
        .collect()
}

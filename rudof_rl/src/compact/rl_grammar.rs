//! The productions of the SPARQL-RL grammar.
//!
//! The numbers in the comments are the numbers of the productions in
//! `sparql-rl-grammar.bnf` of the specification.

use crate::ast::{AggregateFunction, BuiltinFunction};
use crate::compact::grammar::{cut_err, is_name_char, keyword, token, tws0};
use crate::compact::grammar_structs::*;
use crate::compact::{IRes, ParseError, Span};
use crate::term::Direction;
use crate::vocab::{XSD_BOOLEAN, XSD_DECIMAL, XSD_DOUBLE, XSD_INTEGER};
use nom::{
    Err, Input, Parser,
    branch::alt,
    bytes::complete::tag,
    character::complete::multispace0,
    combinator::{map, opt, value},
    multi::{many0, many1, separated_list1},
    sequence::{delimited, preceded},
};

/// The three variants of the triples syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// `DATA` blocks: no variables and no paths.
    Data,
    /// Rule heads: variables, no paths.
    Template,
    /// Rule bodies: variables and paths.
    Pattern,
}

/// What a group graph pattern can contain besides triples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    /// [14] BodyPattern
    Body,
    /// [19] NegationPattern: filters only.
    Negation,
    /// [23] GroupPattern: filters and assignments.
    Group,
}

fn expected<'a, T>(i: Span<'a>, what: &str) -> IRes<'a, T> {
    Err(Err::Error(ParseError::Expected(what.to_owned()).at(i)))
}

fn failure<'a, T>(i: Span<'a>, err: ParseError) -> IRes<'a, T> {
    Err(Err::Failure(err.at(i)))
}

/// Runs a scanner over the input, after white space, and consumes the bytes
/// it reports.
fn scan<'a, T>(i: Span<'a>, what: &str, f: impl Fn(&str) -> Result<Option<(usize, T)>, ParseError>) -> IRes<'a, T> {
    let (i, ()) = tws0(i)?;
    match f(i.fragment()) {
        Ok(Some((len, t))) => {
            let (rest, _) = i.take_split(len);
            Ok((rest, t))
        },
        Ok(None) => expected(i, what),
        Err(e) => failure(i, e),
    }
}

// Statements

/// [5] Prologue1, [3] RuleOrData. A rule set is any sequence of them.
pub(crate) fn statement(i: Span<'_>) -> IRes<'_, RlStatement> {
    alt((base_decl, prefix_decl, version_decl, imports_decl, rule, data)).parse(i)
}

/// White space and comments at the end of the input.
pub(crate) fn end_of_input(i: Span<'_>) -> IRes<'_, bool> {
    let (i, ()) = tws0(i)?;
    Ok((i, i.fragment().is_empty()))
}

/// [6] BaseDecl
fn base_decl(i: Span<'_>) -> IRes<'_, RlStatement> {
    let (i, _) = keyword("BASE")(i)?;
    let (i, iri) = cut_err(iriref(i))?;
    Ok((i, RlStatement::Base(iri)))
}

/// [7] PrefixDecl
fn prefix_decl(i: Span<'_>) -> IRes<'_, RlStatement> {
    let (i, _) = keyword("PREFIX")(i)?;
    let (i, alias) = cut_err(scan(i, "a prefix declaration", |s| Ok(scan_pname_ns(s))))?;
    let (i, iri) = cut_err(iriref(i))?;
    Ok((i, RlStatement::Prefix { alias, iri }))
}

/// [8] VersionDecl
fn version_decl(i: Span<'_>) -> IRes<'_, RlStatement> {
    let (i, _) = keyword("VERSION")(i)?;
    let (i, v) = cut_err(scan(i, "a version label", |s| {
        if s.starts_with("'''") || s.starts_with("\"\"\"") {
            Ok(None)
        } else {
            scan_string(s)
        }
    }))?;
    Ok((i, RlStatement::Version(v)))
}

/// [10] ImportsDecl
fn imports_decl(i: Span<'_>) -> IRes<'_, RlStatement> {
    let (i, _) = keyword("IMPORTS")(i)?;
    let (i, iri) = cut_err(iri(i))?;
    Ok((i, RlStatement::Imports(iri)))
}

/// [11] Rule
fn rule(i: Span<'_>) -> IRes<'_, RlStatement> {
    let (i, _) = keyword("RULE")(i)?;
    cut_err(rule_rest(i))
}

fn rule_rest(i: Span<'_>) -> IRes<'_, RlStatement> {
    let (i, id) = opt(iri).parse(i)?;
    let (i, head) = head_template(i)?;
    let (i, _) = keyword("WHERE")(i)?;
    let (i, ground) = opt(keyword("GROUND")).parse(i)?;
    let (i, body) = body_pattern(i)?;
    Ok((
        i,
        RlStatement::Rule(RuleSyntax {
            id,
            head,
            ground: ground.is_some(),
            body,
        }),
    ))
}

/// [12] Data
fn data(i: Span<'_>) -> IRes<'_, RlStatement> {
    let (i, _) = keyword("DATA")(i)?;
    let (i, triples) = cut_err(delimited(token("{"), opt(|i| triples_block(Mode::Data, i)), token("}")).parse(i))?;
    Ok((i, RlStatement::Data(triples.unwrap_or_default())))
}

/// [13] HeadTemplate
fn head_template(i: Span<'_>) -> IRes<'_, Vec<TriplesSameSubject>> {
    let (i, triples) = delimited(token("{"), opt(|i| triples_block(Mode::Template, i)), token("}")).parse(i)?;
    Ok((i, triples.unwrap_or_default()))
}

/// [14] BodyPattern
fn body_pattern(i: Span<'_>) -> IRes<'_, Vec<BodyElement>> {
    delimited(token("{"), |i| group_graph(Block::Body, i), token("}")).parse(i)
}

/// The inside of [14] BodyPattern, [19] NegationPattern and [23] GroupPattern.
fn group_graph(block: Block, i: Span<'_>) -> IRes<'_, Vec<BodyElement>> {
    let mut out = Vec::new();
    let (mut i, triples) = opt(|i| triples_block(Mode::Pattern, i)).parse(i)?;
    out.extend(triples.map(BodyElement::Triples));
    loop {
        match not_triples(block, i) {
            Ok((rest, element)) => {
                out.push(element);
                let (rest, _) = opt(token(".")).parse(rest)?;
                let (rest, triples) = opt(|i| triples_block(Mode::Pattern, i)).parse(rest)?;
                out.extend(triples.map(BodyElement::Triples));
                i = rest;
            },
            Err(Err::Error(_)) => break,
            Err(e) => return Err(e),
        }
    }
    Ok((i, out))
}

/// [15] BodyNotTriples, [20] NegationPatternNotTriples, [24] GroupPatternNotTriples
fn not_triples(block: Block, i: Span<'_>) -> IRes<'_, BodyElement> {
    match block {
        Block::Body => alt((filter, negation, assignment, group_aggregate)).parse(i),
        Block::Negation => filter(i),
        Block::Group => alt((filter, assignment)).parse(i),
    }
}

/// [16] Filter, [17] Constraint
fn filter(i: Span<'_>) -> IRes<'_, BodyElement> {
    let (i, _) = keyword("FILTER")(i)?;
    let (i, expr) = cut_err(alt((bracketted_expression, builtin_call, function_call)).parse(i))?;
    Ok((i, BodyElement::Filter(expr)))
}

/// [18] Negation
fn negation(i: Span<'_>) -> IRes<'_, BodyElement> {
    let (i, _) = keyword("NOT")(i)?;
    let (i, ground) = cut_err(opt(keyword("GROUND")).parse(i))?;
    let (i, inner) = cut_err(delimited(token("{"), |i| group_graph(Block::Negation, i), token("}")).parse(i))?;
    Ok((
        i,
        BodyElement::Not {
            ground: ground.is_some(),
            inner,
        },
    ))
}

/// [21] Assignment
fn assignment(i: Span<'_>) -> IRes<'_, BodyElement> {
    let (i, _) = keyword("SET")(i)?;
    let (i, (var, expr)) =
        cut_err(delimited(token("("), (var, preceded(token(":="), expression)), token(")")).parse(i))?;
    Ok((i, BodyElement::Set { var, expr }))
}

/// [22] GroupAggregate
fn group_aggregate(i: Span<'_>) -> IRes<'_, BodyElement> {
    let (i, _) = keyword("GROUP")(i)?;
    cut_err(group_aggregate_rest(i))
}

fn group_aggregate_rest(i: Span<'_>) -> IRes<'_, BodyElement> {
    let (i, keys) = opt(preceded(keyword("BY"), many1(var))).parse(i)?;
    let (i, pattern) = delimited(token("{"), |i| group_graph(Block::Group, i), token("}")).parse(i)?;
    let (i, aggregations) = alt((
        map(anon, |()| Vec::new()),
        delimited(
            token("["),
            map(
                opt(separated_list1(token(","), aggregation_assignment)),
                Option::unwrap_or_default,
            ),
            token("]"),
        ),
    ))
    .parse(i)?;
    Ok((
        i,
        BodyElement::Group {
            keys: keys.unwrap_or_default(),
            pattern,
            aggregations,
        },
    ))
}

/// [27] AggregationAssignment, [28] AggregationFunction
fn aggregation_assignment(i: Span<'_>) -> IRes<'_, AggregationSyntax> {
    let (i, v) = var(i)?;
    let (i, _) = token(":=")(i)?;
    let (i, function) = alt((
        value(AggregateFunction::Count, keyword("COUNT")),
        value(AggregateFunction::Min, keyword("MIN")),
        value(AggregateFunction::Max, keyword("MAX")),
        value(AggregateFunction::Sum, keyword("SUM")),
    ))
    .parse(i)?;
    let (i, _) = token("(")(i)?;
    let (i, (distinct, argument)) = if function == AggregateFunction::Count {
        let (i, distinct) = opt(keyword("DISTINCT")).parse(i)?;
        let (i, argument) = alt((map(var, Some), value(None, token("*")))).parse(i)?;
        (i, (distinct.is_some(), argument))
    } else {
        let (i, argument) = var(i)?;
        (i, (false, Some(argument)))
    };
    let (i, _) = token(")")(i)?;
    Ok((
        i,
        AggregationSyntax {
            var: v,
            function,
            distinct,
            argument,
        },
    ))
}

// Triples

/// [30] DataTriplesBlock, [53] TriplesBlockTemplate, [67] TriplesBlockPattern
fn triples_block(mode: Mode, i: Span<'_>) -> IRes<'_, Vec<TriplesSameSubject>> {
    let (mut i, first) = triples_same_subject(mode, i)?;
    let mut out = vec![first];
    loop {
        match token(".")(i) {
            Ok((rest, _)) => {
                i = rest;
                match triples_same_subject(mode, i) {
                    Ok((rest, t)) => {
                        out.push(t);
                        i = rest;
                    },
                    Err(Err::Error(_)) => break,
                    Err(e) => return Err(e),
                }
            },
            Err(Err::Error(_)) => break,
            Err(e) => return Err(e),
        }
    }
    Ok((i, out))
}

/// [31] TriplesSameSubjectData, [54] TriplesSameSubjectTemplate, [69] TriplesSameSubjectPattern
fn triples_same_subject(mode: Mode, i: Span<'_>) -> IRes<'_, TriplesSameSubject> {
    // A node that is a complete triple pattern on its own: the property list can be empty.
    let with_optional_properties = |i| {
        let (i, subject) = alt((
            |i| reified_triple(mode, i),
            |i| blank_node_property_list(mode, i),
            |i| collection(mode, i),
        ))
        .parse(i)?;
        let (i, properties) = opt(|i| property_list_not_empty(mode, i)).parse(i)?;
        Ok((
            i,
            TriplesSameSubject {
                subject,
                properties: properties.unwrap_or_default(),
            },
        ))
    };
    let with_properties = |i| {
        let (i, subject) = var_or_term(mode, i)?;
        let (i, properties) = property_list_not_empty(mode, i)?;
        Ok((i, TriplesSameSubject { subject, properties }))
    };
    alt((with_optional_properties, with_properties)).parse(i)
}

/// [33] PropertyListNotEmptyData, [56] PropertyListNotEmptyTemplate, [71] PropertyListNotEmptyPattern
fn property_list_not_empty(mode: Mode, i: Span<'_>) -> IRes<'_, Vec<Property>> {
    let (mut i, first) = property(mode, i)?;
    let mut out = vec![first];
    loop {
        match token(";")(i) {
            Ok((rest, _)) => {
                i = rest;
                match property(mode, i) {
                    Ok((rest, p)) => {
                        out.push(p);
                        i = rest;
                    },
                    Err(Err::Error(_)) => {},
                    Err(e) => return Err(e),
                }
            },
            Err(Err::Error(_)) => break,
            Err(e) => return Err(e),
        }
    }
    Ok((i, out))
}

fn property(mode: Mode, i: Span<'_>) -> IRes<'_, Property> {
    let (i, verb) = verb(mode, i)?;
    let (i, objects) = separated_list1(token(","), |i| object(mode, i)).parse(i)?;
    Ok((i, Property { verb, objects }))
}

/// [34] VerbData, [88] Verb, [89] VerbPath
fn verb(mode: Mode, i: Span<'_>) -> IRes<'_, Verb> {
    match mode {
        Mode::Data => map(simple_verb, Verb::Path).parse(i),
        Mode::Template => alt((map(var, Verb::Var), map(simple_verb, Verb::Path))).parse(i),
        Mode::Pattern => alt((map(var, Verb::Var), map(path, Verb::Path))).parse(i),
    }
}

/// `iri | 'a'`
fn simple_verb(i: Span<'_>) -> IRes<'_, Path> {
    alt((value(Path::Type, kw_a), map(iri, Path::Iri))).parse(i)
}

/// The keyword `a`, which is case-sensitive.
fn kw_a(i: Span<'_>) -> IRes<'_, ()> {
    scan(i, "'a'", |s| {
        let rest = s.strip_prefix('a');
        Ok(rest
            .filter(|r| !r.starts_with(|c: char| is_name_char(c)))
            .map(|_| (1, ())))
    })
}

/// [90] Path, [91] PathSequence
fn path(i: Span<'_>) -> IRes<'_, Path> {
    let (i, mut steps) = separated_list1(token("/"), path_elt_or_inverse).parse(i)?;
    if steps.len() == 1 {
        Ok((i, steps.remove(0)))
    } else {
        Ok((i, Path::Sequence(steps)))
    }
}

/// [92] PathEltOrInverse
fn path_elt_or_inverse(i: Span<'_>) -> IRes<'_, Path> {
    alt((
        map(preceded(token("^"), path_elt), |p| Path::Inverse(Box::new(p))),
        path_elt,
    ))
    .parse(i)
}

/// [93] PathElt
fn path_elt(i: Span<'_>) -> IRes<'_, Path> {
    alt((simple_verb, delimited(token("("), path, token(")")))).parse(i)
}

/// [36] ObjectData, [58] ObjectTemplate, [73] ObjectPattern
fn object(mode: Mode, i: Span<'_>) -> IRes<'_, ObjectSyntax> {
    let (i, node) = graph_node(mode, i)?;
    let (i, annotations) = many0(|i| annotation(mode, i)).parse(i)?;
    Ok((i, ObjectSyntax { node, annotations }))
}

/// [41] AnnotationData, [63] AnnotationTemplate, [77] AnnotationPattern
fn annotation(mode: Mode, i: Span<'_>) -> IRes<'_, Annotation> {
    alt((
        map(|i| reifier(mode, i), Annotation::Reifier),
        map(
            delimited(token("{|"), |i| property_list_not_empty(mode, i), token("|}")),
            Annotation::Block,
        ),
    ))
    .parse(i)
}

/// [43] ReifierData, [80] Reifier
fn reifier(mode: Mode, i: Span<'_>) -> IRes<'_, Option<Node>> {
    let (i, _) = token("~")(i)?;
    let id = |i| match mode {
        Mode::Data => alt((map(iri, Node::Iri), blank_node)).parse(i),
        _ => alt((map(var, Node::Var), map(iri, Node::Iri), blank_node)).parse(i),
    };
    opt(id).parse(i)
}

/// [37] GraphNodeData, [59] GraphNodeTemplate, [79] GraphNodePattern
fn graph_node(mode: Mode, i: Span<'_>) -> IRes<'_, Node> {
    alt((
        |i| reified_triple(mode, i),
        |i| blank_node_property_list(mode, i),
        |i| collection(mode, i),
        |i| var_or_term(mode, i),
    ))
    .parse(i)
}

/// [39] BlankNodePropertyListData, [61] BlankNodePropertyListTemplate, [75] BlankNodePropertyListPattern
fn blank_node_property_list(mode: Mode, i: Span<'_>) -> IRes<'_, Node> {
    let (i, properties) = delimited(token("["), |i| property_list_not_empty(mode, i), token("]")).parse(i)?;
    Ok((i, Node::BlankNodePropertyList(properties)))
}

/// [40] CollectionData, [62] CollectionTemplate, [76] CollectionPattern
fn collection(mode: Mode, i: Span<'_>) -> IRes<'_, Node> {
    let (i, items) = delimited(token("("), many1(|i| graph_node(mode, i)), token(")")).parse(i)?;
    Ok((i, Node::Collection(items)))
}

/// [94] RDFTermData, [95] VarOrRDFTerm
fn var_or_term(mode: Mode, i: Span<'_>) -> IRes<'_, Node> {
    if mode != Mode::Data
        && let Ok((i, v)) = var(i)
    {
        return Ok((i, Node::Var(v)));
    }
    alt((
        |i| triple_term(mode, i),
        map(iri, Node::Iri),
        map(literal, Node::Literal),
        blank_node,
        value(Node::Nil, nil),
    ))
    .parse(i)
}

/// [49] TripleTermData, [85] TripleTerm
fn triple_term(mode: Mode, i: Span<'_>) -> IRes<'_, Node> {
    let (i, _) = token("<<(")(i)?;
    let (i, subject) = triple_term_node(mode, i)?;
    let (i, verb) = triple_term_verb(mode, i)?;
    let (i, object) = triple_term_node(mode, i)?;
    let (i, _) = token(")>>")(i)?;
    Ok((i, Node::TripleTerm(Box::new(subject), Box::new(verb), Box::new(object))))
}

/// [50] TripleTermSubjectData, [86] TripleTermSubject and the object forms.
fn triple_term_node(mode: Mode, i: Span<'_>) -> IRes<'_, Node> {
    if mode != Mode::Data
        && let Ok((i, v)) = var(i)
    {
        return Ok((i, Node::Var(v)));
    }
    alt((
        |i| triple_term(mode, i),
        map(iri, Node::Iri),
        map(literal, Node::Literal),
        blank_node,
    ))
    .parse(i)
}

fn triple_term_verb(mode: Mode, i: Span<'_>) -> IRes<'_, Verb> {
    match mode {
        Mode::Data => map(simple_verb, Verb::Path).parse(i),
        _ => alt((map(var, Verb::Var), map(simple_verb, Verb::Path))).parse(i),
    }
}

/// [46] ReifiedTripleData, [82] ReifiedTriple
fn reified_triple(mode: Mode, i: Span<'_>) -> IRes<'_, Node> {
    let (i, _) = token("<<")(i)?;
    if i.fragment().starts_with('(') {
        return expected(i, "a reified triple");
    }
    let node = |i| alt((|i| reified_triple(mode, i), |i| triple_term_node(mode, i))).parse(i);
    let (i, subject) = node(i)?;
    let (i, verb) = triple_term_verb(mode, i)?;
    let (i, object) = node(i)?;
    let (i, reifier) = opt(|i| reifier(mode, i)).parse(i)?;
    let (i, _) = token(">>")(i)?;
    Ok((
        i,
        Node::ReifiedTriple {
            subject: Box::new(subject),
            verb: Box::new(verb),
            object: Box::new(object),
            reifier: reifier.map(|r| r.map(Box::new)),
        },
    ))
}

// Expressions

/// [108] Expression, [109] ConditionalOrExpression
pub(crate) fn expression(i: Span<'_>) -> IRes<'_, ExprSyntax> {
    binary_chain(i, conditional_and, &[("||", BinaryOp::Or)])
}

/// [110] ConditionalAndExpression
fn conditional_and(i: Span<'_>) -> IRes<'_, ExprSyntax> {
    binary_chain(i, relational, &[("&&", BinaryOp::And)])
}

fn binary_chain<'a>(
    i: Span<'a>,
    operand: fn(Span<'a>) -> IRes<'a, ExprSyntax>,
    ops: &[(&'static str, BinaryOp)],
) -> IRes<'a, ExprSyntax> {
    let (mut i, mut left) = operand(i)?;
    'outer: loop {
        for (tok, op) in ops {
            if let Ok((rest, _)) = token(tok)(i) {
                let (rest, right) = cut_err(operand(rest))?;
                left = ExprSyntax::Binary(*op, Box::new(left), Box::new(right));
                i = rest;
                continue 'outer;
            }
        }
        break;
    }
    Ok((i, left))
}

/// [112] RelationalExpression
fn relational(i: Span<'_>) -> IRes<'_, ExprSyntax> {
    let (i, left) = additive(i)?;
    const OPS: [(&str, BinaryOp); 6] = [
        ("<=", BinaryOp::LessOrEqual),
        (">=", BinaryOp::GreaterOrEqual),
        ("!=", BinaryOp::NotEqual),
        ("=", BinaryOp::Equal),
        ("<", BinaryOp::Less),
        (">", BinaryOp::Greater),
    ];
    for (tok, op) in OPS {
        if let Ok((rest, _)) = token(tok)(i) {
            let (rest, right) = cut_err(additive(rest))?;
            return Ok((rest, ExprSyntax::Binary(op, Box::new(left), Box::new(right))));
        }
    }
    if let Ok((rest, _)) = keyword("IN")(i) {
        let (rest, list) = cut_err(expression_list(rest))?;
        return Ok((
            rest,
            ExprSyntax::In {
                expr: Box::new(left),
                list,
                negated: false,
            },
        ));
    }
    if let Ok((rest, _)) = (keyword("NOT"), keyword("IN")).parse(i) {
        let (rest, list) = cut_err(expression_list(rest))?;
        return Ok((
            rest,
            ExprSyntax::In {
                expr: Box::new(left),
                list,
                negated: true,
            },
        ));
    }
    Ok((i, left))
}

/// [114] AdditiveExpression
fn additive(i: Span<'_>) -> IRes<'_, ExprSyntax> {
    binary_chain(i, multiplicative, &[("+", BinaryOp::Add), ("-", BinaryOp::Subtract)])
}

/// [115] MultiplicativeExpression
fn multiplicative(i: Span<'_>) -> IRes<'_, ExprSyntax> {
    binary_chain(i, unary, &[("*", BinaryOp::Multiply), ("/", BinaryOp::Divide)])
}

/// [116] UnaryExpression
fn unary(i: Span<'_>) -> IRes<'_, ExprSyntax> {
    let (i, ()) = tws0(i)?;
    let ops = [("!", UnaryOp::Not), ("+", UnaryOp::Plus), ("-", UnaryOp::Minus)];
    for (tok, op) in ops {
        if i.fragment().starts_with(tok) && !i.fragment().starts_with("!=") {
            // A signed number is a literal.
            if op != UnaryOp::Not
                && let Ok(r) = map(literal, ExprSyntax::Literal).parse(i)
            {
                return Ok(r);
            }
            let (rest, _) = token(tok)(i)?;
            let (rest, e) = cut_err(primary(rest))?;
            return Ok((rest, ExprSyntax::Unary(op, Box::new(e))));
        }
    }
    primary(i)
}

/// [117] PrimaryExpression
fn primary(i: Span<'_>) -> IRes<'_, ExprSyntax> {
    alt((
        bracketted_expression,
        builtin_call,
        expr_triple_term,
        iri_or_function,
        map(literal, ExprSyntax::Literal),
        map(var, ExprSyntax::Var),
    ))
    .parse(i)
}

/// [125] BrackettedExpression
fn bracketted_expression(i: Span<'_>) -> IRes<'_, ExprSyntax> {
    delimited(token("("), expression, token(")")).parse(i)
}

/// [118] FunctionCall
fn function_call(i: Span<'_>) -> IRes<'_, ExprSyntax> {
    let (i, f) = iri(i)?;
    let (i, args) = arg_list(i)?;
    Ok((i, ExprSyntax::Call(FunctionSyntax::Iri(f), args)))
}

/// [121] iriOrFunction
fn iri_or_function(i: Span<'_>) -> IRes<'_, ExprSyntax> {
    let (i, f) = iri(i)?;
    match arg_list(i) {
        Ok((rest, args)) => Ok((rest, ExprSyntax::Call(FunctionSyntax::Iri(f), args))),
        Err(Err::Error(_)) => Ok((i, ExprSyntax::Iri(f))),
        Err(e) => Err(e),
    }
}

/// [119] ArgList, [120] ExpressionList
fn arg_list(i: Span<'_>) -> IRes<'_, Vec<ExprSyntax>> {
    alt((
        value(Vec::new(), nil),
        delimited(token("("), separated_list1(token(","), expression), token(")")),
    ))
    .parse(i)
}

fn expression_list(i: Span<'_>) -> IRes<'_, Vec<ExprSyntax>> {
    arg_list(i)
}

/// [122] ExprTripleTerm
fn expr_triple_term(i: Span<'_>) -> IRes<'_, ExprSyntax> {
    let (i, _) = token("<<(")(i)?;
    let term = |i| {
        alt((
            expr_triple_term,
            map(iri, ExprSyntax::Iri),
            map(literal, ExprSyntax::Literal),
            map(var, ExprSyntax::Var),
        ))
        .parse(i)
    };
    let (i, s) = cut_err(term(i))?;
    let (i, p) = cut_err(alt((map(var, ExprSyntax::Var), map(simple_verb, path_as_expr))).parse(i))?;
    let (i, o) = cut_err(term(i))?;
    let (i, _) = cut_err(token(")>>")(i))?;
    Ok((i, ExprSyntax::TripleTerm(Box::new(s), Box::new(p), Box::new(o))))
}

fn path_as_expr(p: Path) -> ExprSyntax {
    match p {
        Path::Iri(iri) => ExprSyntax::Iri(iri),
        _ => ExprSyntax::Iri(IriRef::Iri(crate::vocab::RDF_TYPE.to_owned())),
    }
}

/// [126] BuiltInCall
fn builtin_call(i: Span<'_>) -> IRes<'_, ExprSyntax> {
    let (start, name) = scan(i, "a function name", |s| {
        let len = s
            .char_indices()
            .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '_'))
            .map(|(n, _)| n)
            .unwrap_or(s.len());
        if len == 0 || s[len..].starts_with(|c: char| is_name_char(c)) {
            return Ok(None);
        }
        Ok(Some((len, s[..len].to_owned())))
    })?;
    let Some((function, min, max)) = BuiltinFunction::from_keyword(&name) else {
        return expected(i, "a function name");
    };
    let (rest, args) = match function {
        BuiltinFunction::Now | BuiltinFunction::Uuid | BuiltinFunction::StrUuid => {
            map(nil, |()| Vec::new()).parse(start)?
        },
        _ => arg_list(start)?,
    };
    if args.len() < min || max.is_some_and(|max| args.len() > max) {
        return failure(
            i,
            ParseError::SyntaxError(format!("{name} has {} arguments", args.len())),
        );
    }
    Ok((rest, ExprSyntax::Call(FunctionSyntax::Builtin(function), args)))
}

// Terminals

/// [105] iri
fn iri(i: Span<'_>) -> IRes<'_, IriRef> {
    alt((map(iriref, IriRef::Iri), prefixed_name)).parse(i)
}

/// [127] IRIREF
fn iriref(i: Span<'_>) -> IRes<'_, String> {
    scan(i, "an IRI", scan_iriref)
}

/// [106] PrefixedName
fn prefixed_name(i: Span<'_>) -> IRes<'_, IriRef> {
    scan(i, "a prefixed name", |s| {
        let Some((len, prefix)) = scan_pname_ns(s) else {
            return Ok(None);
        };
        let (local_len, local) = scan_pn_local(&s[len..])?.unwrap_or((0, String::new()));
        Ok(Some((len + local_len, IriRef::Prefixed { prefix, local })))
    })
}

/// [107] BlankNode
fn blank_node(i: Span<'_>) -> IRes<'_, Node> {
    alt((
        map(
            |i| scan(i, "a blank node", |s| Ok(scan_blank_node_label(s))),
            Node::Label,
        ),
        value(Node::Anon, anon),
    ))
    .parse(i)
}

/// [151] ANON
fn anon(i: Span<'_>) -> IRes<'_, ()> {
    value((), preceded(tws0, (tag("["), multispace0, tag("]")))).parse(i)
}

/// [149] NIL
fn nil(i: Span<'_>) -> IRes<'_, ()> {
    value((), preceded(tws0, (tag("("), multispace0, tag(")")))).parse(i)
}

/// [97] Var
fn var(i: Span<'_>) -> IRes<'_, String> {
    scan(i, "a variable", |s| Ok(scan_var(s)))
}

/// [98] RDFLiteral, [99] NumericLiteral, [103] BooleanLiteral
fn literal(i: Span<'_>) -> IRes<'_, LiteralSyntax> {
    alt((rdf_literal, numeric_literal, boolean_literal)).parse(i)
}

fn rdf_literal(i: Span<'_>) -> IRes<'_, LiteralSyntax> {
    let (i, lexical) = scan(i, "a string", scan_string)?;
    if let Ok((rest, (lang, direction))) = scan(i, "a language tag", |s| {
        if s.starts_with('@') { scan_lang_dir(s) } else { Ok(None) }
    }) {
        // No white space between the string and the tag.
        if !i.fragment().starts_with('@') {
            return failure(i, ParseError::Expected("a language tag after the string".to_owned()));
        }
        return Ok((
            rest,
            LiteralSyntax::Lang {
                lexical,
                lang,
                direction,
            },
        ));
    }
    if let Ok((rest, _)) = token("^^")(i) {
        let (rest, datatype) = cut_err(iri(rest))?;
        return Ok((rest, LiteralSyntax::Typed { lexical, datatype }));
    }
    Ok((i, LiteralSyntax::Simple(lexical)))
}

fn numeric_literal(i: Span<'_>) -> IRes<'_, LiteralSyntax> {
    scan(i, "a number", |s| Ok(scan_number(s)))
}

fn boolean_literal(i: Span<'_>) -> IRes<'_, LiteralSyntax> {
    scan(i, "a boolean", |s| {
        for b in ["true", "false"] {
            if s.len() >= b.len()
                && s[..b.len()].eq_ignore_ascii_case(b)
                && !s[b.len()..].starts_with(|c: char| is_name_char(c))
            {
                return Ok(Some((
                    b.len(),
                    LiteralSyntax::Builtin {
                        lexical: b.to_owned(),
                        datatype: XSD_BOOLEAN,
                    },
                )));
            }
        }
        Ok(None)
    })
}

// Scanners. Each one looks at the start of a string and returns the number
// of bytes of the terminal and its value.

fn is_pn_chars_base(c: char) -> bool {
    matches!(c,
        'A'..='Z' | 'a'..='z'
        | '\u{00C0}'..='\u{00D6}' | '\u{00D8}'..='\u{00F6}' | '\u{00F8}'..='\u{02FF}'
        | '\u{0370}'..='\u{037D}' | '\u{037F}'..='\u{1FFF}' | '\u{200C}'..='\u{200D}'
        | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}' | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}' | '\u{10000}'..='\u{EFFFF}')
}

fn is_pn_chars_u(c: char) -> bool {
    is_pn_chars_base(c) || c == '_'
}

fn is_pn_chars(c: char) -> bool {
    is_pn_chars_u(c)
        || c == '-'
        || c.is_ascii_digit()
        || c == '\u{00B7}'
        || ('\u{0300}'..='\u{036F}').contains(&c)
        || ('\u{203F}'..='\u{2040}').contains(&c)
}

/// The length of `((PN_CHARS|'.')* PN_CHARS)?`: a name that does not end with a dot.
fn name_tail(s: &str) -> usize {
    let mut end = 0;
    for (n, c) in s.char_indices() {
        if is_pn_chars(c) {
            end = n + c.len_utf8();
        } else if c != '.' {
            break;
        }
    }
    end
}

/// [128] PNAME_NS
fn scan_pname_ns(s: &str) -> Option<(usize, String)> {
    let len = match s.chars().next() {
        Some(c) if is_pn_chars_base(c) => c.len_utf8() + name_tail(&s[c.len_utf8()..]),
        _ => 0,
    };
    s[len..].starts_with(':').then(|| (len + 1, s[..len].to_owned()))
}

/// [157] PN_LOCAL, with the reserved character escapes decoded.
fn scan_pn_local(s: &str) -> Result<Option<(usize, String)>, ParseError> {
    let mut out = String::new();
    // The length and the decoded value up to the last character that can end a name.
    let mut end = (0, 0);
    let mut chars = s.char_indices().peekable();
    let mut first = true;
    while let Some((n, c)) = chars.next() {
        let next = n + c.len_utf8();
        if c == '%' {
            let hex: String = s[next..].chars().take(2).collect();
            if hex.len() == 2 && hex.chars().all(|h| h.is_ascii_hexdigit()) {
                out.push('%');
                out.push_str(&hex);
                chars.next();
                chars.next();
                end = (next + 2, out.len());
            } else {
                break;
            }
        } else if c == '\\' {
            match s[next..].chars().next() {
                Some(e) if "_~.-!$&'()*+,;=/?#@%".contains(e) => {
                    out.push(e);
                    chars.next();
                    end = (next + e.len_utf8(), out.len());
                },
                _ => return Err(ParseError::InvalidEscape(format!("\\{}", &s[next..]))),
            }
        } else if (first && (is_pn_chars_u(c) || c == ':' || c.is_ascii_digit()))
            || (!first && (is_pn_chars(c) || c == ':'))
        {
            out.push(c);
            end = (next, out.len());
        } else if !first && c == '.' {
            out.push(c);
        } else {
            break;
        }
        first = false;
    }
    if end.0 == 0 {
        return Ok(None);
    }
    out.truncate(end.1);
    Ok(Some((end.0, out)))
}

/// [130] BLANK_NODE_LABEL
fn scan_blank_node_label(s: &str) -> Option<(usize, String)> {
    let rest = s.strip_prefix("_:")?;
    let c = rest.chars().next()?;
    if !(is_pn_chars_u(c) || c.is_ascii_digit()) {
        return None;
    }
    let len = c.len_utf8() + name_tail(&rest[c.len_utf8()..]);
    Some((2 + len, rest[..len].to_owned()))
}

/// [131] VAR1, [132] VAR2
fn scan_var(s: &str) -> Option<(usize, String)> {
    let rest = s.strip_prefix(['?', '$'])?;
    let is_var_char = |c: char| {
        is_pn_chars_u(c)
            || c.is_ascii_digit()
            || c == '\u{00B7}'
            || ('\u{0300}'..='\u{036F}').contains(&c)
            || ('\u{203F}'..='\u{2040}').contains(&c)
    };
    let first = rest.chars().next()?;
    if !(is_pn_chars_u(first) || first.is_ascii_digit()) {
        return None;
    }
    let len = rest.find(|c: char| !is_var_char(c)).unwrap_or(rest.len());
    Some((1 + len, rest[..len].to_owned()))
}

/// [133] LANG_DIR. RDF 1.2 only has the base directions `ltr` and `rtl`.
#[allow(clippy::type_complexity)]
fn scan_lang_dir(s: &str) -> Result<Option<(usize, (String, Option<Direction>))>, ParseError> {
    let Some(rest) = s.strip_prefix('@') else {
        return Ok(None);
    };
    let primary = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
    if primary == 0 {
        return Ok(None);
    }
    let mut len = primary;
    loop {
        let tail = &rest[len..];
        if tail.starts_with('-') && !tail.starts_with("--") {
            let sub = tail[1..]
                .find(|c: char| !c.is_ascii_alphanumeric())
                .unwrap_or(tail.len() - 1);
            if sub == 0 {
                break;
            }
            len += 1 + sub;
        } else {
            break;
        }
    }
    let lang = rest[..len].to_owned();
    let tail = &rest[len..];
    if let Some(dir) = tail.strip_prefix("--") {
        let dlen = dir.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(dir.len());
        let direction = match &dir[..dlen] {
            "ltr" => Direction::Ltr,
            "rtl" => Direction::Rtl,
            other => {
                return Err(ParseError::InvalidLangTag {
                    lang: format!("{lang}--{other}"),
                });
            },
        };
        return Ok(Some((1 + len + 2 + dlen, (lang, Some(direction)))));
    }
    Ok(Some((1 + len, (lang, None))))
}

/// [134]-[142] INTEGER, DECIMAL, DOUBLE and their signed forms. The longest
/// match wins: `1.` is the integer `1` followed by a dot, `1.e2` is a double.
fn scan_number(s: &str) -> Option<(usize, LiteralSyntax)> {
    let b = s.as_bytes();
    let mut n = 0;
    if n < b.len() && (b[n] == b'+' || b[n] == b'-') {
        n += 1;
    }
    let int_start = n;
    while n < b.len() && b[n].is_ascii_digit() {
        n += 1;
    }
    let int_digits = n - int_start;
    let mut datatype = XSD_INTEGER;
    let exponent = |m: usize| -> Option<usize> {
        let mut k = m;
        if k < b.len() && (b[k] == b'e' || b[k] == b'E') {
            k += 1;
            if k < b.len() && (b[k] == b'+' || b[k] == b'-') {
                k += 1;
            }
            let digits = k;
            while k < b.len() && b[k].is_ascii_digit() {
                k += 1;
            }
            (k > digits).then_some(k)
        } else {
            None
        }
    };
    if n < b.len() && b[n] == b'.' {
        let mut m = n + 1;
        while m < b.len() && b[m].is_ascii_digit() {
            m += 1;
        }
        let frac_digits = m - n - 1;
        if let Some(e) = exponent(m).filter(|_| int_digits + frac_digits > 0) {
            n = e;
            datatype = XSD_DOUBLE;
        } else if frac_digits > 0 {
            n = m;
            datatype = XSD_DECIMAL;
        }
    } else if int_digits > 0
        && let Some(e) = exponent(n)
    {
        n = e;
        datatype = XSD_DOUBLE;
    }
    if int_digits == 0 && datatype == XSD_INTEGER {
        return None;
    }
    Some((
        n,
        LiteralSyntax::Builtin {
            lexical: s[..n].to_owned(),
            datatype,
        },
    ))
}

fn hex_char(hex: &str, len: usize) -> Result<char, ParseError> {
    let digits: String = hex.chars().take(len).collect();
    if digits.len() != len || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(ParseError::InvalidEscape(format!("\\u{digits}")));
    }
    let code = u32::from_str_radix(&digits, 16).map_err(|_| ParseError::InvalidEscape(digits.clone()))?;
    char::from_u32(code).ok_or(ParseError::InvalidEscape(format!("\\U{digits}")))
}

/// [127] IRIREF, with numeric escapes decoded.
fn scan_iriref(s: &str) -> Result<Option<(usize, String)>, ParseError> {
    let Some(rest) = s.strip_prefix('<') else {
        return Ok(None);
    };
    let mut out = String::new();
    let mut chars = rest.char_indices();
    while let Some((n, c)) = chars.next() {
        match c {
            '>' => return Ok(Some((n + 2, out))),
            '\\' => {
                let kind = chars.next().map(|(_, k)| k);
                let len = match kind {
                    Some('u') => 4,
                    Some('U') => 8,
                    _ => return Ok(None),
                };
                let ch = hex_char(&rest[n + 2..], len)?;
                if ch <= ' ' || "<>\"{}|^`\\".contains(ch) {
                    return Ok(None);
                }
                out.push(ch);
                for _ in 0..len {
                    chars.next();
                }
            },
            c if c <= ' ' || "<\"{}|^`".contains(c) => return Ok(None),
            c => out.push(c),
        }
    }
    Ok(None)
}

/// [143]-[146] the four string forms, with escapes decoded.
fn scan_string(s: &str) -> Result<Option<(usize, String)>, ParseError> {
    let (quote, long) = if s.starts_with("\"\"\"") {
        ("\"\"\"", true)
    } else if s.starts_with("'''") {
        ("'''", true)
    } else if s.starts_with('"') {
        ("\"", false)
    } else if s.starts_with('\'') {
        ("'", false)
    } else {
        return Ok(None);
    };
    let body = &s[quote.len()..];
    let mut out = String::new();
    let mut chars = body.char_indices();
    while let Some((n, c)) = chars.next() {
        if body[n..].starts_with(quote) {
            return Ok(Some((quote.len() + n + quote.len(), out)));
        }
        match c {
            '\\' => {
                let Some((_, e)) = chars.next() else {
                    return Ok(None);
                };
                match e {
                    't' => out.push('\t'),
                    'b' => out.push('\u{8}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    'f' => out.push('\u{C}'),
                    '"' => out.push('"'),
                    '\'' => out.push('\''),
                    '\\' => out.push('\\'),
                    'u' | 'U' => {
                        let len = if e == 'u' { 4 } else { 8 };
                        out.push(hex_char(&body[n + 2..], len)?);
                        for _ in 0..len {
                            chars.next();
                        }
                    },
                    other => return Err(ParseError::InvalidEscape(format!("\\{other}"))),
                }
            },
            '\n' | '\r' if !long => return Ok(None),
            c => out.push(c),
        }
    }
    Ok(None)
}

/// Turns a nom error into the error of the parser.
pub(crate) fn nom_error(e: Err<crate::compact::LocatedParseError>) -> ParseError {
    match e {
        Err::Error(e) | Err::Failure(e) => e.into(),
        Err::Incomplete(_) => ParseError::SyntaxError("incomplete input".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_take_the_longest_match() {
        fn lex(s: &str) -> Option<&str> {
            scan_number(s).map(|(n, _)| &s[..n])
        }
        assert_eq!(lex("1. ."), Some("1"));
        assert_eq!(lex("1.5"), Some("1.5"));
        assert_eq!(lex(".5"), Some(".5"));
        assert_eq!(lex("1.e2"), Some("1.e2"));
        assert_eq!(lex("-12E3"), Some("-12E3"));
        assert_eq!(lex("+"), None);
        assert_eq!(lex("."), None);
    }

    #[test]
    fn blank_node_labels_do_not_end_with_a_dot() {
        assert_eq!(scan_blank_node_label("_:b1. ."), Some((4, "b1".to_owned())));
        assert_eq!(scan_blank_node_label("_:a.b "), Some((5, "a.b".to_owned())));
    }

    #[test]
    fn base_directions_are_lower_case() {
        assert!(scan_lang_dir("@en--ltr").unwrap().is_some());
        assert!(scan_lang_dir("@en--LTR").is_err());
        assert_eq!(scan_lang_dir("@en-GB x").unwrap().unwrap().0, 6);
    }

    #[test]
    fn local_names_decode_escapes() {
        assert_eq!(scan_pn_local("a\\.b.").unwrap(), Some((4, "a.b".to_owned())));
        assert_eq!(scan_pn_local("x%20y").unwrap(), Some((5, "x%20y".to_owned())));
    }

    #[test]
    fn iris_reject_spaces() {
        assert_eq!(scan_iriref("<iri with space>").unwrap(), None);
        assert_eq!(
            scan_iriref("<http://a/b>").unwrap(),
            Some((12, "http://a/b".to_owned()))
        );
    }
}

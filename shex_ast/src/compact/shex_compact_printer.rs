/// This file converts ShEx AST to ShEx compact syntax
use crate::{
    IriOrStr,
    ast::{
        Annotation, BNode, NodeConstraint, NodeKind, NumericFacet, ObjectValue, Pattern, ReifierConstraint, Schema,
        SemAct, Shape, ShapeDecl, ShapeExpr, ShapeExprLabel, StringFacet, TripleExpr, TripleExprLabel,
        TripleTermConstraint, TripleTermPredicate, XsFacet,
        iri_exclusion::IriExclusion,
        iri_ref_or_wildcard::IriRefOrWildcard,
        language_exclusion::{LanguageExclusion, language_stem_text, language_text},
        literal_exclusion::LiteralExclusion,
        string_or_wildcard::StringOrWildcard,
        value_set_value::ValueSetValue,
    },
};
use colored::*;
use prefixmap::{IriRef, PrefixMap};
use pretty::{Arena, DocAllocator, DocBuilder, RefDoc};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::literal::{BaseDirection, ConcreteLiteral, Lang, NumericLiteral};
use rust_decimal::Decimal;
use std::{
    borrow::Cow,
    io::{self, Write},
    marker::PhantomData,
};
use tracing::trace;

use crate::compact::compact_printer::is_bare_numeric;
use crate::pp_object_value;

/// Struct that can be used to pretty print ShEx schemas
///
/// Example:
/// ```
/// use shex_ast::compact::ShExFormatter;
/// use shex_ast::{Schema, ShapeExprLabel, ShapeExpr};
/// use rudof_iri::{IriS, iri};
///
/// let mut schema = Schema::new(&iri!("http://default/"));
/// schema.add_prefix("ex", &IriS::new_unchecked("http://example.org/"));
/// schema.add_shape(ShapeExprLabel::iri_unchecked("http://example.org/S"), ShapeExpr::empty_shape(), false);
///
/// let expected = "prefix ex: <http://example.org/>\nex:S {  }\n";
///
/// // `.without_colors()`: `ShExFormatter::default()` colorizes; this
/// // example compares against plain text.
/// assert_eq!(ShExFormatter::default().without_colors().format_schema(&schema), expected);
/// ```
#[derive(Debug, Clone)]
pub struct ShExFormatter {
    keyword_color: Option<Color>,
    string_color: Option<Color>,
    prefix_color: Option<Color>,
    semicolon_color: Option<Color>,
    localname_color: Option<Color>,
}

impl ShExFormatter {
    pub fn keyword_color(&self) -> Option<Color> {
        self.keyword_color
    }

    pub fn prefix_color(&self) -> Option<Color> {
        self.prefix_color
    }

    pub fn semicolon_color(&self) -> Option<Color> {
        self.semicolon_color
    }

    pub fn localname_color(&self) -> Option<Color> {
        self.localname_color
    }

    #[must_use]
    pub fn with_keyword_color(mut self, color: Option<Color>) -> ShExFormatter {
        self.keyword_color = color;
        self
    }
    #[must_use]
    pub fn with_prefix_color(mut self, color: Option<Color>) -> ShExFormatter {
        self.prefix_color = color;
        self
    }

    #[must_use]
    pub fn with_semicolon_color(mut self, color: Option<Color>) -> ShExFormatter {
        self.semicolon_color = color;
        self
    }

    #[must_use]
    pub fn with_string_color(mut self, color: Option<Color>) -> ShExFormatter {
        self.string_color = color;
        self
    }

    #[must_use]
    pub fn with_localname_color(mut self, color: Option<Color>) -> ShExFormatter {
        self.localname_color = color;
        self
    }

    /// Changes the formatter to avoid showing colors
    #[must_use]
    pub fn without_colors(self) -> ShExFormatter {
        self.with_keyword_color(None)
            .with_localname_color(None)
            .with_prefix_color(None)
            .with_string_color(None)
            .with_semicolon_color(None)
    }

    pub fn format_schema(&self, schema: &Schema) -> String {
        let arena = Arena::<()>::new();
        let mut printer = ShExCompactPrinter::new(schema, &arena);
        printer = printer.with_keyword_color(self.keyword_color);
        printer = printer.with_string_color(self.string_color);
        printer = printer.with_qualify_localname_color(self.localname_color);
        printer = printer.with_qualify_prefix_color(self.prefix_color);
        printer = printer.with_qualify_semicolon_color(self.semicolon_color);
        printer.pretty_print()
    }

    pub fn write_schema<W: Write>(&self, schema: &Schema, writer: &mut W) -> Result<(), io::Error> {
        let arena = Arena::<()>::new();
        let mut printer = ShExCompactPrinter::new(schema, &arena);
        printer = printer.with_keyword_color(self.keyword_color);
        printer = printer.with_string_color(self.string_color);
        printer = printer.with_qualify_localname_color(self.localname_color);
        printer = printer.with_qualify_prefix_color(self.prefix_color);
        printer = printer.with_qualify_semicolon_color(self.semicolon_color);
        printer.pretty_print_write(writer)
    }
}

impl Default for ShExFormatter {
    fn default() -> Self {
        Self {
            keyword_color: DEFAULT_KEYWORD_COLOR,
            prefix_color: DEFAULT_QUALIFY_ALIAS_COLOR,
            semicolon_color: DEFAULT_QUALIFY_SEMICOLON_COLOR,
            string_color: DEFAULT_STRING_COLOR,
            localname_color: DEFAULT_QUALIFY_LOCALNAME_COLOR,
        }
    }
}

struct ShExCompactPrinter<'a, A>
where
    A: Clone,
{
    width: usize,
    indent: isize,
    keyword_color: Option<Color>,
    string_color: Option<Color>,
    schema: &'a Schema,
    doc: &'a Arena<'a, A>,
    marker: PhantomData<A>,
    prefixmap: PrefixMap,
}

const DEFAULT_WIDTH: usize = 100;
const DEFAULT_INDENT: isize = 4;
const DEFAULT_QUALIFY_ALIAS_COLOR: Option<Color> = Some(Color::Blue);
const DEFAULT_QUALIFY_SEMICOLON_COLOR: Option<Color> = Some(Color::BrightGreen);
const DEFAULT_QUALIFY_LOCALNAME_COLOR: Option<Color> = Some(Color::Black);
const DEFAULT_KEYWORD_COLOR: Option<Color> = Some(Color::BrightBlue);
const DEFAULT_STRING_COLOR: Option<Color> = Some(Color::Red);

impl<'a, A> ShExCompactPrinter<'a, A>
where
    A: Clone,
{
    pub fn new(schema: &'a Schema, doc: &'a Arena<'a, A>) -> ShExCompactPrinter<'a, A> {
        ShExCompactPrinter {
            width: DEFAULT_WIDTH,
            indent: DEFAULT_INDENT,
            keyword_color: DEFAULT_KEYWORD_COLOR,
            string_color: DEFAULT_STRING_COLOR,
            schema,
            doc,
            marker: PhantomData,
            prefixmap: schema
                .prefixmap()
                .unwrap_or_default()
                .with_base(schema.base())
                .with_qualify_localname_color(DEFAULT_QUALIFY_LOCALNAME_COLOR)
                .with_qualify_prefix_color(DEFAULT_QUALIFY_ALIAS_COLOR)
                .with_qualify_semicolon_color(DEFAULT_QUALIFY_SEMICOLON_COLOR),
        }
    }

    pub fn with_keyword_color(mut self, color: Option<Color>) -> Self {
        self.keyword_color = color;
        self
    }

    pub fn with_string_color(mut self, color: Option<Color>) -> Self {
        self.string_color = color;
        self
    }

    pub fn with_qualify_prefix_color(mut self, color: Option<Color>) -> Self {
        self.prefixmap = self.prefixmap.with_qualify_prefix_color(color);
        self
    }

    pub fn with_qualify_semicolon_color(mut self, color: Option<Color>) -> Self {
        self.prefixmap = self.prefixmap.with_qualify_semicolon_color(color);
        self
    }

    pub fn with_qualify_localname_color(mut self, color: Option<Color>) -> Self {
        self.prefixmap = self.prefixmap.with_qualify_localname_color(color);
        self
    }

    /// Pretty print to a String
    pub fn pretty_print(&self) -> String {
        let doc = self.pp_schema();
        doc.pretty(self.width).to_string()
    }

    /// Writes a ShEx schema to a `std::io::Write` object
    pub fn pretty_print_write<W: Write>(&self, writer: &mut W) -> Result<(), io::Error> {
        let doc = self.pp_schema();
        doc.render(self.width, writer)
    }

    fn pp_schema(&self) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.opt_pp(self.schema.prefixmap(), self.pp_prefix_map())
            .append(self.opt_pp(self.schema.base(), self.pp_base()))
            .append(self.opt_pp(self.schema.imports(), self.pp_imports()))
            .append(self.opt_pp(self.schema.start_actions(), self.pp_actions()))
            .append(self.opt_pp(self.schema.start(), self.pp_start()))
            .append(self.opt_pp(self.schema.shapes(), self.pp_shape_decls()))
    }

    fn pp_imports(&self) -> impl Fn(&Vec<IriOrStr>, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |imports, printer| {
            if imports.is_empty() {
                self.doc.nil()
            } else {
                let mut docs = Vec::new();
                for import in imports {
                    docs.push(
                        self.keyword("import")
                            .append(self.space())
                            .append(printer.pp_iri_or_str(import)),
                    )
                }
                self.doc
                    .intersperse(docs, self.doc.hardline())
                    .append(self.doc.hardline())
            }
        }
    }

    fn pp_shape_decls(
        &self,
    ) -> impl Fn(&Vec<ShapeDecl>, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |shape_decls, printer| {
            let mut docs = Vec::new();
            for sd in shape_decls {
                docs.push(printer.pp_shape_decl(sd))
            }
            printer
                .doc
                .intersperse(docs, printer.doc.hardline())
                .append(printer.doc.hardline())
        }
    }

    fn pp_shape_decl(&self, sd: &ShapeDecl) -> DocBuilder<'a, Arena<'a, A>, A> {
        let abstract_ = if sd.is_abstract {
            self.keyword("ABSTRACT ")
        } else {
            self.doc.nil()
        };
        abstract_
            .append(self.pp_label(&sd.id))
            .append(self.space())
            .append(self.pp_shape_expr(&sd.shape_expr))
    }

    fn pp_start(&self) -> impl Fn(&ShapeExpr, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |se, printer| {
            printer
                .keyword("start")
                .append(printer.space())
                .append("=")
                .append(printer.space())
                .append(printer.pp_shape_expr(se))
                .append(printer.doc.hardline())
        }
    }

    /// Renders a `shapeExpression` (`shapeOr`), the entry point for any
    /// position where a full shape expression is expected.
    fn pp_shape_expr(&self, se: &ShapeExpr) -> DocBuilder<'a, Arena<'a, A>, A> {
        match se {
            ShapeExpr::ShapeOr { shape_exprs } => {
                let mut docs = Vec::new();
                for sew in shape_exprs {
                    docs.push(self.pp_shape_expr_and(&sew.se))
                }
                self.doc
                    .intersperse(docs, self.keyword(" OR "))
                    .group()
                    .nest(self.indent)
            },
            _ => self.pp_shape_expr_and(se),
        }
    }

    /// Renders a `shapeAnd`: a `shapeNot` (`self.pp_shape_expr_not`), or several joined by `AND`.
    fn pp_shape_expr_and(&self, se: &ShapeExpr) -> DocBuilder<'a, Arena<'a, A>, A> {
        match se {
            ShapeExpr::ShapeAnd { shape_exprs } => {
                trace!("Displaying ShapeExpr::ShapeAnd");
                let mut docs = Vec::new();
                for sew in shape_exprs {
                    docs.push(self.pp_shape_expr_not(&sew.se))
                }
                self.doc
                    .intersperse(docs, self.keyword(" AND "))
                    .group()
                    .nest(self.indent)
            },
            _ => self.pp_shape_expr_not(se),
        }
    }

    /// Renders a `shapeNot`: an optional `NOT` followed by a `shapeAtom` (`self.pp_shape_expr_atom`).
    fn pp_shape_expr_not(&self, se: &ShapeExpr) -> DocBuilder<'a, Arena<'a, A>, A> {
        match se {
            ShapeExpr::ShapeNot { shape_expr } => self
                .doc
                .nil()
                .append(self.keyword("NOT "))
                .append(self.pp_shape_expr_atom(&shape_expr.se)),
            _ => self.pp_shape_expr_atom(se),
        }
    }

    /// Renders a `shapeAtom`. A `ShapeAnd`/`ShapeOr`/`ShapeNot` can only
    /// appear here wrapped in parentheses, since a bare `shapeAtom` never
    /// admits those directly (that is what makes e.g. `NOT (NOT IRI)` require
    /// its inner parentheses).
    fn pp_shape_expr_atom(&self, se: &ShapeExpr) -> DocBuilder<'a, Arena<'a, A>, A> {
        match se {
            ShapeExpr::Ref(ref_) => self.doc.text("@").append(self.pp_label(ref_)),
            ShapeExpr::Shape(s) => self.pp_shape(s),
            ShapeExpr::NodeConstraint(nc) => self.pp_node_constraint(nc),
            ShapeExpr::TripleTermConstraint(ttc) => self.pp_triple_term(ttc),
            ShapeExpr::External => self.pp_external(),
            ShapeExpr::ShapeAnd { .. } | ShapeExpr::ShapeOr { .. } | ShapeExpr::ShapeNot { .. } => self
                .doc
                .text("(")
                .append(self.pp_shape_expr(se))
                .append(self.doc.text(")")),
        }
    }

    fn space(&self) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.space()
    }

    /// Renders `<<( S P O )>>`, or `TRIPLE` for a constraint that accepts any triple term
    fn pp_triple_term(&self, ttc: &TripleTermConstraint) -> DocBuilder<'a, Arena<'a, A>, A> {
        let mark = match ttc.asserted {
            Some(true) => self.keyword("ASSERTED "),
            Some(false) => self.keyword("NONASSERTED "),
            None => self.doc.nil(),
        };
        let body = if ttc.subject.is_none() && ttc.predicate.is_none() && ttc.object.is_none() {
            self.keyword("TRIPLE")
        } else {
            let predicate = match &ttc.predicate {
                None => self.doc.text("."),
                Some(TripleTermPredicate::IriRef(iri)) => self.pp_iri_ref(iri),
                Some(TripleTermPredicate::Values(nc)) => self.pp_node_constraint(nc),
            };
            self.doc
                .text("<<( ")
                .append(self.pp_opt_shape_expr(ttc.subject()))
                .append(self.space())
                .append(predicate)
                .append(self.space())
                .append(self.pp_opt_shape_expr(ttc.object()))
                .append(self.doc.text(" )>>"))
        };
        mark.append(body)
            .append(self.opt_pp1(&ttc.annotations, self.pp_annotations()))
            .append(self.opt_pp1(&ttc.sem_acts, self.pp_actions()))
    }

    fn pp_opt_shape_expr(&self, se: Option<&ShapeExpr>) -> DocBuilder<'a, Arena<'a, A>, A> {
        match se {
            Some(se) => self.pp_shape_expr(se),
            None => self.doc.text("."),
        }
    }

    /// Renders a block `{| R |}` with its cardinality. Each triple expression is a shape in the block.
    fn pp_reifier(&self, rc: &ReifierConstraint) -> DocBuilder<'a, Arena<'a, A>, A> {
        let start = match &rc.shape_expr {
            // An empty shape keeps the meaning, and it is a start that only a shape expression has
            Some(se) if starts_as_triple_expr(se) => self.doc.text("{| {  } ").append(self.keyword("AND ")),
            _ => self.doc.text("{| "),
        };
        let body = match rc.shape_expr.as_deref() {
            Some(se @ ShapeExpr::ShapeOr { .. }) if starts_as_triple_expr(se) => self.pp_shape_expr_atom(se),
            se => self.pp_opt_shape_expr(se),
        };
        start
            .append(body)
            .append(self.doc.text(" |}"))
            .append(self.pp_cardinality(&rc.min, &rc.max))
    }

    fn pp_reifiers(
        &self,
    ) -> impl Fn(&Vec<ReifierConstraint>, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |reifiers, printer| {
            let docs: Vec<_> = reifiers
                .iter()
                .map(|rc| printer.space().append(printer.pp_reifier(rc)))
                .collect();
            printer.doc.concat(docs)
        }
    }

    fn pp_shape(&self, s: &Shape) -> DocBuilder<'a, Arena<'a, A>, A> {
        let closed = match (s.is_closed(), s.is_closed_non_asserted()) {
            (true, true) => self.keyword("CLOSED ALL "),
            (true, false) => self.keyword("CLOSED "),
            (false, true) => self.keyword("CLOSED NONASSERTED "),
            (false, false) => self.doc.nil(),
        };
        let extra = self
            .opt_pp1(&s.extra, self.pp_extra("EXTRA "))
            .append(self.opt_pp1(&s.extra_non_asserted, self.pp_extra("EXTRA NONASSERTED ")));
        let extends = self.opt_pp1(&s.extends, self.pp_extends());
        let annotations = self.opt_pp1(&s.annotations, self.pp_annotations());
        let sem_acts = self.opt_pp1(&s.sem_acts, self.pp_actions());
        closed
            .append(extra)
            .append(extends)
            .append(self.doc.text("{"))
            .append(self.doc.line())
            .append(self.opt_pp(s.triple_expr(), self.pp_triple_expr()))
            .nest(self.indent)
            .append(self.doc.line())
            .append(self.doc.text("}"))
            .append(annotations)
            .append(sem_acts)
            .group()
    }

    fn pp_extends(
        &self,
    ) -> impl Fn(&Vec<ShapeExprLabel>, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |vs, printer| {
            let mut docs = Vec::new();
            for v in vs {
                docs.push(
                    printer
                        .keyword("EXTENDS")
                        .append(printer.space())
                        .append(printer.pp_reference(v)),
                )
            }
            printer
                .doc
                .nil()
                .append(printer.doc.intersperse(docs, printer.doc.space()))
                .append(printer.space())
        }
    }

    fn pp_annotations(
        &self,
    ) -> impl Fn(&Vec<Annotation>, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |vs, printer| {
            let mut docs = Vec::new();
            for a in vs {
                docs.push(printer.pp_annotation(a))
            }
            printer
                .doc
                .nil()
                .append(printer.space())
                .append(printer.doc.intersperse(docs, printer.doc.softline()))
        }
    }

    fn pp_triple_expr(
        &self,
    ) -> impl Fn(&TripleExpr, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> + '_ {
        move |te, printer| printer.pp_te_top(te)
    }

    /// Renders a triple expression at a position where it is the whole
    /// `tripleExpression` (the shape body itself). Only wraps it in
    /// parentheses when that is the only way to express it (i.e. it carries
    /// an `id`, which in ShExC can only be attached to a `unaryTripleExpr`).
    fn pp_te_top(&self, te: &TripleExpr) -> DocBuilder<'a, Arena<'a, A>, A> {
        match te {
            TripleExpr::EachOf {
                id,
                min,
                max,
                sem_acts,
                annotations,
                ..
            }
            | TripleExpr::OneOf {
                id,
                min,
                max,
                sem_acts,
                annotations,
                ..
            } if id.is_some()
                || sem_acts.is_some()
                || annotations.is_some()
                || !matches!((min, max), (None, None) | (Some(1), Some(1))) =>
            {
                self.pp_te_unary(te)
            },
            _ => self.pp_te_body(te),
        }
    }

    /// Renders the natural (unwrapped) textual form of a triple expression.
    fn pp_te_body(&self, te: &TripleExpr) -> DocBuilder<'a, Arena<'a, A>, A> {
        match te {
            TripleExpr::EachOf { expressions, .. } => {
                let mut docs = Vec::new();
                for e in expressions {
                    docs.push(self.pp_te_unary(&e.te))
                }
                self.doc.intersperse(docs, self.doc.text(";").append(self.doc.line()))
            },
            TripleExpr::OneOf { expressions, .. } => {
                let mut docs = Vec::new();
                for e in expressions {
                    docs.push(self.pp_te_unary(&e.te))
                }
                self.doc.intersperse(docs, self.doc.text(" |").append(self.doc.line()))
            },
            TripleExpr::TripleConstraint {
                id,
                negated,
                inverse,
                non_asserted,
                predicate,
                value_expr,
                min,
                max,
                reifiers,
                sem_acts,
                annotations,
            } => {
                let doc_expr = match value_expr {
                    Some(se) => self.pp_shape_expr(se),
                    None => self.doc.text("."),
                };
                self.opt_pp1(id, self.pp_te_id_prefix())
                    .append(if *non_asserted == Some(true) {
                        self.keyword("NONASSERTED ")
                    } else {
                        self.doc.nil()
                    })
                    .append(self.pp_negated(negated))
                    .append(self.pp_inverse(inverse))
                    .append(match predicate {
                        Some(predicate) => self.pp_iri_ref(predicate),
                        None => self.doc.text("."),
                    })
                    .append(self.doc.space())
                    .append(doc_expr)
                    .append(self.pp_cardinality(min, max))
                    .append(self.opt_pp1(reifiers, self.pp_reifiers()))
                    .append(self.opt_pp1(annotations, self.pp_annotations()))
                    .append(self.opt_pp1(sem_acts, self.pp_actions()))
            },
            TripleExpr::Ref(label) => self.doc.text("&").append(self.pp_triple_expr_label(label)),
        }
    }

    /// Renders a triple expression at a position where it must be a
    /// `unaryTripleExpr` (an element of an `EachOf`/`OneOf` list). Compound
    /// expressions (`EachOf`/`OneOf`) are only valid there wrapped in
    /// parentheses (`bracketedTripleExpr`), which is also the only place
    /// their cardinality, semantic actions and annotations can be attached.
    fn pp_te_unary(&self, te: &TripleExpr) -> DocBuilder<'a, Arena<'a, A>, A> {
        match te {
            TripleExpr::TripleConstraint { .. } | TripleExpr::Ref(_) => self.pp_te_body(te),
            TripleExpr::EachOf {
                id,
                min,
                max,
                sem_acts,
                annotations,
                ..
            }
            | TripleExpr::OneOf {
                id,
                min,
                max,
                sem_acts,
                annotations,
                ..
            } => self
                .opt_pp1(id, self.pp_te_id_prefix())
                .append(self.doc.text("("))
                .append(self.pp_te_body(te))
                .append(self.doc.text(")"))
                .append(self.pp_cardinality(min, max))
                .append(self.opt_pp1(annotations, self.pp_annotations()))
                .append(self.opt_pp1(sem_acts, self.pp_actions())),
        }
    }

    fn pp_te_id_prefix(
        &self,
    ) -> impl Fn(&TripleExprLabel, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |label, printer| {
            printer
                .doc
                .text("$")
                .append(printer.pp_triple_expr_label(label))
                .append(printer.space())
        }
    }

    fn pp_triple_expr_label(&self, label: &TripleExprLabel) -> DocBuilder<'a, Arena<'a, A>, A> {
        match label {
            TripleExprLabel::IriRef { value } => self.pp_iri_ref(value),
            TripleExprLabel::BNode { value } => self.pp_bnode(value),
        }
    }

    // type DB<'a, A> = DocBuilder<'a, Arena<'a, A>, A>;

    fn pp_negated(&self, negated: &Option<bool>) -> DocBuilder<'a, Arena<'a, A>, A> {
        match negated {
            Some(true) => self.doc.text("!"),
            _ => self.doc.nil(),
        }
    }

    fn pp_inverse(&self, inverse: &Option<bool>) -> DocBuilder<'a, Arena<'a, A>, A> {
        match inverse {
            Some(true) => self.doc.text("^"),
            _ => self.doc.nil(),
        }
    }

    fn pp_cardinality(&self, min: &Option<i32>, max: &Option<i32>) -> DocBuilder<'a, Arena<'a, A>, A> {
        match (min, max) {
            (Some(1), Some(1)) | (None, None) => self.doc.nil(),
            (Some(0), Some(1)) => self.doc.space().append(self.doc.text("?")),
            (Some(0) | None, Some(-1)) => self.doc.space().append(self.doc.text("*")),
            (Some(1), Some(-1) | None) => self.doc.space().append(self.doc.text("+")),
            (Some(m), Some(n)) => self
                .doc
                .space()
                .append(self.doc.text("{"))
                .append(self.doc.text(m.to_string()))
                .append(self.doc.text(","))
                .append(self.doc.text(n.to_string()))
                .append(self.doc.text("}")),
            (Some(m), None) => self
                .doc
                .space()
                .append(self.doc.text("{"))
                .append(self.doc.text(m.to_string()))
                .append(self.doc.text(",}")),
            (None, Some(n)) => self
                .doc
                .space()
                .append(self.doc.text("{,"))
                .append(self.doc.text(n.to_string()))
                .append(self.doc.text("}")),
        }
    }

    fn pp_extra(
        &self,
        extra: &'static str,
    ) -> impl Fn(&Vec<IriRef>, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |es, printer| {
            let mut docs = Vec::new();
            for e in es {
                docs.push(printer.pp_iri_ref(e))
            }
            printer
                .doc
                .nil()
                .append(printer.keyword(extra))
                .append(printer.doc.intersperse(docs, printer.doc.space()))
                .append(printer.space())
        }
    }

    fn pp_annotation(&self, annotation: &Annotation) -> DocBuilder<'a, Arena<'a, A>, A> {
        let predicate = self.pp_iri_ref(&annotation.predicate());
        let object = self.pp_object_value(&annotation.object());
        self.keyword("//")
            .append(self.space())
            .append(predicate)
            .append(self.space())
            .append(object)
    }

    fn pp_object_value(&self, object_value: &ObjectValue) -> DocBuilder<'a, Arena<'a, A>, A> {
        match object_value {
            ObjectValue::IriRef(iri_ref) => self.pp_iri_ref(iri_ref),
            ObjectValue::Literal(lit) => self.pp_literal(lit),
            ObjectValue::TripleTerm(_) => pp_object_value(object_value, self.doc, &self.prefixmap),
        }
    }

    fn pp_literal(&self, literal: &ConcreteLiteral) -> DocBuilder<'a, Arena<'a, A>, A> {
        match literal {
            ConcreteLiteral::StringLiteral {
                lexical_form,
                lang,
                direction,
            } => self.pp_string_literal(lexical_form, lang, *direction),
            ConcreteLiteral::DatatypeLiteral { lexical_form, datatype } if is_bare_numeric(lexical_form, datatype) => {
                self.doc.text(lexical_form.clone())
            },
            ConcreteLiteral::DatatypeLiteral { lexical_form, datatype }
            | ConcreteLiteral::WrongDatatypeLiteral {
                lexical_form, datatype, ..
            } => self
                .pp_string(lexical_form)
                .append(self.doc.text("^^"))
                .append(self.pp_iri_ref(datatype)),
            ConcreteLiteral::NumericLiteral(lit) => self.pp_numeric_literal(lit),
            ConcreteLiteral::BooleanLiteral(b) => self.doc.text(if *b { "true" } else { "false" }),
            ConcreteLiteral::DatetimeLiteral(dt) => self
                .pp_string(&dt.to_string())
                .append(self.doc.text("^^"))
                .append(self.doc.text("<http://www.w3.org/2001/XMLSchema#dateTime>")),
        }
    }

    fn pp_string_literal(
        &self,
        lexical_form: &str,
        lang: &Option<Lang>,
        direction: Option<BaseDirection>,
    ) -> DocBuilder<'a, Arena<'a, A>, A> {
        match lang {
            Some(lang) => self
                .pp_string(lexical_form)
                .append(self.doc.text(language_text(lang.as_str(), direction))),
            None => self.pp_string(lexical_form),
        }
    }

    fn pp_string(&self, str: &str) -> DocBuilder<'a, Arena<'a, A>, A> {
        // '"', '\', '\n' and '\r' can't appear bare inside a STRING_LITERAL2
        // and must be written using their ECHAR escape sequence.
        let escaped = str
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r");
        let s = format!("\"{escaped}\"");
        if let Some(color) = self.string_color {
            self.doc.text(s.as_str().color(color).to_string())
        } else {
            self.doc.text(s)
        }
    }

    fn pp_node_constraint(&self, nc: &NodeConstraint) -> DocBuilder<'a, Arena<'a, A>, A> {
        // A node constraint without node kind, datatype, values or facets
        // accepts any node: in ShExC, that is `.`
        let any =
            nc.node_kind().is_none() && nc.datatype().is_none() && nc.values().is_none() && nc.xs_facet().is_none();
        let doc = if any { self.doc.text(".") } else { self.doc.nil() };
        doc.append(self.opt_pp(nc.node_kind(), self.pp_node_kind()))
            .append(self.opt_pp(nc.datatype(), self.pp_datatype()))
            .append(self.opt_pp(nc.values(), self.pp_value_set()))
            .append(self.opt_pp(nc.xs_facet(), self.pp_xsfacets()))
            .append(self.opt_pp1(&nc.annotations(), self.pp_annotations()))
            .append(self.opt_pp1(&nc.sem_acts(), self.pp_actions()))
    }

    fn pp_node_kind(&self) -> impl Fn(&NodeKind, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |nk, printer| match nk {
            NodeKind::Iri => printer.keyword("IRI"),
            NodeKind::BNode => printer.keyword("BNODE"),
            NodeKind::NonLiteral => printer.keyword("NONLITERAL"),
            NodeKind::Literal => printer.keyword("LITERAL"),
        }
    }

    fn pp_value_set(
        &self,
    ) -> impl Fn(&Vec<ValueSetValue>, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |values, printer| {
            let mut docs = Vec::new();
            for v in values {
                docs.push(printer.pp_value_set_value(v))
            }
            printer.doc.space().append(printer.enclose_space(
                "[",
                printer.doc.intersperse(docs, printer.doc.space()),
                "]",
            ))
        }
    }

    fn pp_xsfacets(&self) -> impl Fn(&Vec<XsFacet>, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |xsfacets, printer| {
            let mut docs = Vec::new();
            for v in xsfacets {
                docs.push(printer.pp_xsfacet(v))
            }
            printer
                .doc
                .space()
                .append(printer.doc.intersperse(docs, printer.doc.space()))
        }
    }

    fn pp_xsfacet(&self, xsfacet: &XsFacet) -> DocBuilder<'a, Arena<'a, A>, A> {
        match xsfacet {
            XsFacet::NumericFacet(nf) => self.pp_numericfacet(nf),
            XsFacet::StringFacet(sf) => self.pp_stringfacet(sf),
        }
    }

    fn pp_numericfacet(&self, nf: &NumericFacet) -> DocBuilder<'a, Arena<'a, A>, A> {
        match nf {
            NumericFacet::FractionDigits(fd) => self
                .keyword("FRACTIONDIGITS")
                .append(self.space())
                .append(self.pp_usize(fd)),
            NumericFacet::TotalDigits(td) => self
                .keyword("TOTALDIGITS")
                .append(self.space())
                .append(self.pp_usize(td)),
            NumericFacet::MinInclusive(m) => self
                .keyword("MININCLUSIVE")
                .append(self.space())
                .append(self.pp_numeric_literal(m)),
            NumericFacet::MaxInclusive(m) => self
                .keyword("MAXINCLUSIVE")
                .append(self.space())
                .append(self.pp_numeric_literal(m)),
            NumericFacet::MinExclusive(m) => self
                .keyword("MINEXCLUSIVE")
                .append(self.space())
                .append(self.pp_numeric_literal(m)),
            NumericFacet::MaxExclusive(m) => self
                .keyword("MAXEXCLUSIVE")
                .append(self.space())
                .append(self.pp_numeric_literal(m)),
        }
    }

    fn pp_stringfacet(&self, sf: &StringFacet) -> DocBuilder<'a, Arena<'a, A>, A> {
        match sf {
            StringFacet::Length(l) => self.keyword("LENGTH").append(self.space()).append(self.pp_usize(l)),
            StringFacet::MinLength(l) => self.keyword("MINLENGTH").append(self.space()).append(self.pp_usize(l)),
            StringFacet::MaxLength(l) => self.keyword("MAXLENGTH").append(self.space()).append(self.pp_usize(l)),
            StringFacet::Pattern(pat) => self.pp_pattern(pat),
        }
    }

    fn pp_pattern(&self, pattern: &Pattern) -> DocBuilder<'a, Arena<'a, A>, A> {
        let flags = match &pattern.flags {
            Some(flags) => flags.clone(),
            None => "".to_owned(),
        };
        let escaped = escape_pattern(&pattern.str);
        let str = format!("/{escaped}/{flags}");
        self.doc.text(str)
    }

    fn pp_datatype(&self) -> impl Fn(&IriRef, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |dt, printer| printer.pp_iri_ref(dt)
    }

    fn pp_external(&self) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.keyword("EXTERNAL")
    }

    fn pp_value_set_value(&self, v: &ValueSetValue) -> DocBuilder<'a, Arena<'a, A>, A> {
        match v {
            ValueSetValue::ObjectValue(ov) => pp_object_value(ov, self.doc, &self.prefixmap),

            ValueSetValue::IriStem { stem } => self.pp_iri_ref(stem).append(self.doc.text("~")),
            ValueSetValue::IriStemRange { stem, exclusions } => match stem {
                IriRefOrWildcard::IriRef(iri) => self
                    .pp_iri_ref(iri)
                    .append(self.doc.text("~"))
                    .append(self.pp_iri_exclusions(exclusions)),
                IriRefOrWildcard::Wildcard => self.doc.text(".").append(self.pp_iri_exclusions(exclusions)),
            },

            ValueSetValue::LiteralStem { stem } => self.pp_string(stem).append(self.doc.text("~")),
            ValueSetValue::LiteralStemRange { stem, exclusions } => match stem {
                StringOrWildcard::String(s) => self
                    .pp_string(s)
                    .append(self.doc.text("~"))
                    .append(self.pp_literal_exclusions(exclusions)),
                StringOrWildcard::Wildcard => self.doc.text(".").append(self.pp_literal_exclusions(exclusions)),
            },

            ValueSetValue::Language {
                language_tag,
                base_direction,
            } => self.doc.text(language_text(language_tag.as_str(), *base_direction)),
            ValueSetValue::LanguageStem { stem, base_direction } => {
                self.doc.text(language_stem_text(stem, *base_direction))
            },
            ValueSetValue::LanguageStemRange {
                stem,
                base_direction,
                exclusions,
            } => self
                .doc
                .text(language_stem_text(stem, *base_direction))
                .append(self.pp_language_exclusions(exclusions)),
        }
    }

    fn pp_iri_exclusions(&self, exclusions: &Option<Vec<IriExclusion>>) -> DocBuilder<'a, Arena<'a, A>, A> {
        match exclusions {
            None => self.doc.nil(),
            Some(excs) => {
                let mut docs = Vec::new();
                for e in excs {
                    docs.push(self.doc.text("-").append(match e {
                        IriExclusion::Iri(iri) => self.pp_iri_ref(iri),
                        IriExclusion::IriStem(iri) => self.pp_iri_ref(iri).append(self.doc.text("~")),
                    }))
                }
                self.doc.space().append(self.doc.intersperse(docs, self.doc.space()))
            },
        }
    }

    fn pp_literal_exclusions(&self, exclusions: &Option<Vec<LiteralExclusion>>) -> DocBuilder<'a, Arena<'a, A>, A> {
        match exclusions {
            None => self.doc.nil(),
            Some(excs) => {
                let mut docs = Vec::new();
                for e in excs {
                    docs.push(self.doc.text("-").append(match e {
                        LiteralExclusion::Literal(s) => self.pp_string(s),
                        LiteralExclusion::LiteralStem(s) => self.pp_string(s).append(self.doc.text("~")),
                    }))
                }
                self.doc.space().append(self.doc.intersperse(docs, self.doc.space()))
            },
        }
    }

    fn pp_language_exclusions(&self, exclusions: &Option<Vec<LanguageExclusion>>) -> DocBuilder<'a, Arena<'a, A>, A> {
        match exclusions {
            None => self.doc.nil(),
            Some(excs) => {
                let docs = excs.iter().map(|e| self.doc.text(format!("-{e}")));
                self.doc.space().append(self.doc.intersperse(docs, self.doc.space()))
            },
        }
    }

    fn pp_label(&self, ref_: &ShapeExprLabel) -> DocBuilder<'a, Arena<'a, A>, A> {
        match ref_ {
            ShapeExprLabel::BNode { value } => self.pp_bnode(value),
            ShapeExprLabel::IriRef { value } => self.pp_iri_ref(value),
            ShapeExprLabel::Start => self.keyword("START"),
        }
    }

    fn pp_reference(&self, ref_: &ShapeExprLabel) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text("@").append(self.pp_label(ref_))
    }

    fn pp_numeric_literal(&self, value: &NumericLiteral) -> DocBuilder<'a, Arena<'a, A>, A> {
        match value {
            NumericLiteral::Integer(n) => self.pp_isize(&(*n as isize)),
            NumericLiteral::Decimal(d) => self.pp_decimal(d),
            NumericLiteral::Double(d) => self.pp_double(d),
            NumericLiteral::Long(l) => self.pp_isize(&(*l as isize)),
            NumericLiteral::Float(f) => self.pp_float(&(*f as f64)),
            NumericLiteral::Byte(b) => self.pp_byte(b),
            NumericLiteral::Short(s) => self.pp_short(s),
            NumericLiteral::NonNegativeInteger(n) => self.pp_non_negative_integer(n),
            NumericLiteral::UnsignedLong(u) => self.pp_unsigned_long(u),
            NumericLiteral::UnsignedInt(u) => self.pp_unsigned_int(u),
            NumericLiteral::UnsignedShort(u) => self.pp_unsigned_short(u),
            NumericLiteral::UnsignedByte(n) => self.pp_unsigned_byte(n),
            NumericLiteral::PositiveInteger(n) => self.pp_positive_integer(n),
            NumericLiteral::NegativeInteger(n) => self.pp_negative_integer(n),
            NumericLiteral::NonPositiveInteger(n) => self.pp_non_positive_integer(n),
        }
    }

    fn pp_bnode(&self, value: &BNode) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(format!("{value}"))
    }

    fn pp_isize(&self, value: &isize) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(value.to_string())
    }

    /// A DECIMAL in ShExC needs a `.`: `5` would be read back as an INTEGER
    fn pp_decimal(&self, value: &Decimal) -> DocBuilder<'a, Arena<'a, A>, A> {
        let s = value.to_string();
        if s.contains('.') {
            self.doc.text(s)
        } else {
            self.doc.text(format!("{s}.0"))
        }
    }

    /// A DOUBLE in ShExC needs an exponent (`5E0`): `5` or `5.0` would be read
    /// back as an INTEGER or a DECIMAL. NaN and infinities have no numeric
    /// syntax, so they are typed literals.
    fn pp_double(&self, value: &f64) -> DocBuilder<'a, Arena<'a, A>, A> {
        if value.is_finite() {
            self.doc.text(format!("{value:E}"))
        } else {
            let lexical = if value.is_nan() {
                "NaN"
            } else if value.is_sign_positive() {
                "INF"
            } else {
                "-INF"
            };
            self.doc
                .text(format!("\"{lexical}\"^^<http://www.w3.org/2001/XMLSchema#double>"))
        }
    }

    fn pp_float(&self, value: &f64) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(value.to_string())
    }

    fn pp_byte(&self, value: &i8) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(value.to_string())
    }

    fn pp_short(&self, value: &i16) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(value.to_string())
    }

    fn pp_non_negative_integer(&self, value: &u128) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(value.to_string())
    }

    fn pp_unsigned_long(&self, value: &u64) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(value.to_string())
    }

    fn pp_unsigned_int(&self, value: &u32) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(value.to_string())
    }

    fn pp_unsigned_short(&self, value: &u16) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(value.to_string())
    }

    fn pp_unsigned_byte(&self, value: &u8) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(value.to_string())
    }

    fn pp_positive_integer(&self, value: &u128) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(value.to_string())
    }

    fn pp_negative_integer(&self, value: &i128) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(value.to_string())
    }

    fn pp_non_positive_integer(&self, value: &i128) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(value.to_string())
    }

    fn pp_usize(&self, value: &usize) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(value.to_string())
    }

    fn pp_iri_ref(&self, value: &IriRef) -> DocBuilder<'a, Arena<'a, A>, A> {
        match value {
            IriRef::Iri(iri) => self.pp_iri(iri),
            IriRef::Prefixed { prefix, local } => self
                .doc
                .text(prefix.clone())
                .append(self.doc.text(":"))
                .append(self.doc.text(local.clone())),
        }
    }

    fn pp_iri_or_str(&self, iri_or_str: &IriOrStr) -> DocBuilder<'a, Arena<'a, A>, A> {
        match iri_or_str {
            IriOrStr::IriRef(iri) => self.pp_iri_ref(iri),
            IriOrStr::String(str) => self.doc.text(format!("<{str}>")),
        }
    }

    fn keyword<U>(&self, s: U) -> DocBuilder<'a, Arena<'a, A>, A>
    where
        U: Into<Cow<'a, str>>,
    {
        if let Some(color) = self.keyword_color {
            let data: Cow<'_, str> = s.into();
            let s: String = match data {
                Cow::Owned(t) => t,
                Cow::Borrowed(t) => t.into(),
            };
            self.doc.text(s.as_str().color(color).to_string())
        } else {
            let s: String = s.into().into();
            self.doc.text(s)
        }
    }

    fn pp_actions(&self) -> impl Fn(&Vec<SemAct>, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |actions, printer| {
            let mut docs = Vec::new();
            for a in actions {
                docs.push(printer.pp_action(a))
            }
            printer
                .doc
                .intersperse(docs, printer.doc.hardline())
                .append(printer.doc.hardline())
        }
    }

    fn pp_action(&self, a: &SemAct) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc
            .text("%")
            .append(self.pp_iri_ref(&a.name()))
            .append(match a.code() {
                None => self.doc.text("%"),
                Some(str) => {
                    // '%' and '\' can't appear bare in a codeDecl's CODE body
                    // (a bare '%' would be ambiguous with the closing "%}"),
                    // so they must be re-escaped when printed back.
                    let escaped = str.replace('\\', "\\\\").replace('%', "\\%");
                    self.doc
                        .text("{")
                        .append(self.doc.text(escaped))
                        .append(self.doc.text("%}"))
                },
            })
    }

    fn pp_base(&self) -> impl Fn(&IriS, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |base, printer| {
            printer
                .keyword("base")
                .append(printer.doc.space())
                .append(printer.pp_iri_unqualified(base))
                .append(printer.doc.hardline())
        }
    }

    fn pp_prefix_map(&self) -> impl Fn(&PrefixMap, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A> {
        move |pm, printer| {
            let mut pms: Vec<DocBuilder<'a, Arena<'a, A>, A>> = Vec::new();
            for (alias, iri) in pm.map.clone().into_iter() {
                pms.push(
                    printer
                        .doc
                        .nil()
                        .append(printer.keyword("prefix"))
                        .append(printer.doc.space())
                        .append(printer.doc.text(alias))
                        .append(printer.doc.text(":"))
                        .append(printer.doc.space())
                        .append(printer.pp_iri_unqualified(&iri)),
                )
            }
            printer
                .doc
                .intersperse(pms, printer.doc.hardline())
                .append(printer.doc.hardline())
        }
    }

    fn pp_iri_unqualified(&self, iri: &IriS) -> DocBuilder<'a, Arena<'a, A>, A> {
        let str = format!("<{iri}>");
        self.doc.text(str)
    }

    fn pp_iri(&self, iri: &IriS) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(self.prefixmap.qualify(iri))
    }

    /*fn pp_str(&self, str: &str) -> DocBuilder<'a, Arena<'a, A>, A> {
        self.doc.text(str.to_string())
    }*/

    fn opt_pp<V>(
        &self,
        maybe: Option<V>,
        pp: impl Fn(&V, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A>,
    ) -> DocBuilder<'a, Arena<'a, A>, A> {
        match maybe {
            None => self.doc.nil(),
            Some(ref v) => pp(v, self),
        }
    }

    fn opt_pp1<V>(
        &self,
        maybe: &Option<V>,
        pp: impl Fn(&V, &ShExCompactPrinter<'a, A>) -> DocBuilder<'a, Arena<'a, A>, A>,
    ) -> DocBuilder<'a, Arena<'a, A>, A> {
        match maybe {
            None => self.doc.nil(),
            Some(v) => pp(v, self),
        }
    }

    fn is_empty(&self, d: &DocBuilder<'a, Arena<'a, A>, A>) -> bool {
        use pretty::Doc::*;
        match &**d {
            Nil => true,
            FlatAlt(t1, t2) | Union(t1, t2) => Self::is_empty_ref(t1) && Self::is_empty_ref(t2),
            Group(t) | Nest(_, t) | Annotated(_, t) => Self::is_empty_ref(t),
            _ => false,
        }
    }

    fn is_empty_ref(rd: &RefDoc<'a, A>) -> bool {
        use pretty::Doc::*;
        match &**rd {
            Nil => true,
            FlatAlt(t1, t2) | Union(t1, t2) => Self::is_empty_ref(t1) && Self::is_empty_ref(t2),
            Group(t) | Nest(_, t) | Annotated(_, t) => Self::is_empty_ref(t),
            _ => false,
        }
    }

    pub fn enclose_space(
        &self,
        left: &'a str,
        middle: DocBuilder<'a, Arena<'a, A>, A>,
        right: &'a str,
    ) -> DocBuilder<'a, Arena<'a, A>, A> {
        if self.is_empty(&middle) {
            self.doc.text(left).append(right)
        } else {
            self.doc
                .text(left)
                .append(self.doc.line())
                .append(middle)
                .nest(self.indent)
                .append(self.doc.line())
                .append(right)
                .group()
        }
    }
}

/// In a block `{| … |}`, a parenthesis or an IRI starts a triple expression, not a shape expression.
fn starts_as_triple_expr(se: &ShapeExpr) -> bool {
    match se {
        ShapeExpr::ShapeOr { shape_exprs } => shape_exprs
            .first()
            .is_some_and(|w| matches!(w.se, ShapeExpr::ShapeOr { .. }) || starts_as_triple_expr(&w.se)),
        ShapeExpr::ShapeAnd { shape_exprs } => shape_exprs.first().is_some_and(|w| {
            matches!(w.se, ShapeExpr::ShapeOr { .. } | ShapeExpr::ShapeAnd { .. }) || starts_as_triple_expr(&w.se)
        }),
        ShapeExpr::NodeConstraint(nc) => nc.node_kind().is_none() && nc.datatype().is_some(),
        _ => false,
    }
}

/// Escapes the characters that the ShExC grammar does not allow in a pattern. The parser removes the
/// escape of '/', because it has no meaning in the regex itself.
fn escape_pattern(regex: &str) -> String {
    let mut escaped = String::new();
    let mut chars = regex.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('/') => escaped.push_str("\\/"),
                next => {
                    escaped.push(c);
                    escaped.extend(next);
                },
            },
            '/' => escaped.push_str("\\/"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            c => escaped.push(c),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ShExParser;
    use prefixmap::PrefixMap;
    use rudof_iri::IriS;
    use rudof_iri::iri;

    #[test]
    fn empty_schema() {
        let mut pm = PrefixMap::new();
        pm.add_prefix("", IriS::new_unchecked("http://example.org/"));
        pm.add_prefix("schema", IriS::new_unchecked("https://schema.org/"));
        let schema = Schema::new(&iri!("http://default/")).with_prefixmap(Some(pm));
        let s = ShExFormatter::default().without_colors().format_schema(&schema);
        assert_eq!(
            s,
            "prefix : <http://example.org/>\nprefix schema: <https://schema.org/>\n"
        );
    }
    #[test]
    fn a_group_keeps_the_cardinality_of_its_only_expression() {
        let source = IriS::new_unchecked("http://example.org/s");
        for (group, printed) in [
            ("(:p . {2})*", "(:p . {2,2}) *"),
            ("((:p . ; :q .){2,3})?", "((:p .; :q .) {2,3}) ?"),
            ("(:p . )*", ":p . *"),
        ] {
            let shexc = format!("PREFIX : <http://example.org/>\n:S {{ {group} }}");
            let schema = ShExParser::parse(&shexc, None, &source).unwrap();
            let formatted = ShExFormatter::default().without_colors().format_schema(&schema);
            assert!(formatted.contains(printed), "{group}: {formatted}");
            assert_eq!(
                ShExParser::parse(&formatted, None, &source).unwrap(),
                schema,
                "{formatted}"
            );
        }
    }

    #[test]
    fn patterns_roundtrip() {
        for pattern in ["a/b", r"a\/b", r"\\/", r"^\d+\s\p{L}$", "a\nb\r", r"\\d", "\""] {
            let shape = ShapeExpr::node_constraint(NodeConstraint::new().with_pattern(pattern));
            let mut schema = Schema::default();
            schema.add_shape(
                ShapeExprLabel::iri(IriS::new_unchecked("http://example.org/S")),
                shape,
                false,
            );
            let shexc = ShExFormatter::default().without_colors().format_schema(&schema);
            let source = IriS::new_unchecked("http://example.org/");
            let again = ShExParser::parse(&shexc, None, &source).unwrap_or_else(|e| panic!("{shexc}: {e}"));
            let ShapeExpr::NodeConstraint(nc) = &again.shapes().unwrap()[0].shape_expr else {
                panic!("{shexc}");
            };
            let expected = match pattern {
                r"a\/b" => "a/b",
                "a\nb\r" => r"a\nb\r",
                other => other,
            };
            assert_eq!(nc.xs_facet(), Some(vec![XsFacet::pattern(expected)]), "{shexc}");
        }
    }

    #[test]
    fn numeric_literals_are_printed_bare_and_roundtrip() {
        use crate::compact::ShExParser;
        let src = "<http://a.example/S> { <http://a.example/p> [0 00 +1 -2 0.0 .5 1e0 0.0E-1] }";
        let schema = ShExParser::parse(src, None, &iri!("http://default/")).unwrap();
        let printed = ShExFormatter::default().without_colors().format_schema(&schema);
        assert!(printed.contains("[ 0 00 +1 -2 0.0 .5 1e0 0.0E-1 ]"), "{printed}");
        let reparsed = ShExParser::parse(&printed, None, &iri!("http://default/")).unwrap();
        assert_eq!(schema, reparsed);
    }

    #[test]
    fn numeric_datatype_literals_with_non_bare_lexical_form_are_quoted() {
        use crate::compact::ShExParser;
        let src = r#"<http://a.example/S> { <http://a.example/p> ["x"^^<http://www.w3.org/2001/XMLSchema#integer> " 1"^^<http://www.w3.org/2001/XMLSchema#integer>] }"#;
        let schema = ShExParser::parse(src, None, &iri!("http://default/")).unwrap();
        let printed = ShExFormatter::default().without_colors().format_schema(&schema);
        assert!(printed.contains(r#""x"^^"#), "{printed}");
        assert!(printed.contains(r#"" 1"^^"#), "{printed}");
        let reparsed = ShExParser::parse(&printed, None, &iri!("http://default/")).unwrap();
        assert_eq!(schema, reparsed);
    }

    #[test]
    fn a_block_with_a_parenthesis_or_a_datatype_is_a_shape_expression() {
        let source = IriS::new_unchecked("http://example.org/s");
        let integer = NodeConstraint::new().with_datatype(IriRef::iri(IriS::new_unchecked(
            "http://www.w3.org/2001/XMLSchema#integer",
        )));
        let integer = ShapeExpr::node_constraint(integer);
        let iri = ShapeExpr::node_constraint(NodeConstraint::new().with_node_kind(NodeKind::Iri));
        let or = ShapeExpr::or(vec![iri.clone(), integer.clone()]);
        for (se, printed) in [
            (integer.clone(), "{| {  } AND"),
            (ShapeExpr::and(vec![or.clone(), iri.clone()]), "{| {  } AND ("),
            (ShapeExpr::or(vec![integer, iri.clone()]), "{| {  } AND ("),
            (or, "{| IRI OR "),
            (iri, "{| IRI |}"),
        ] {
            let reifiers = vec![ReifierConstraint::new(Some(se))];
            let predicate = IriRef::iri(IriS::new_unchecked("http://example.org/p"));
            let te =
                TripleExpr::triple_constraint(None, None, predicate, None, None, None).with_reifiers(Some(reifiers));
            let mut schema = Schema::default();
            let label = ShapeExprLabel::iri(IriS::new_unchecked("http://example.org/S"));
            schema.add_shape(label, ShapeExpr::shape(Shape::default().with_expression(te)), false);
            let shexc = ShExFormatter::default().without_colors().format_schema(&schema);
            assert!(shexc.contains(printed), "{shexc}");
            let again = ShExParser::parse(&shexc, None, &source).unwrap_or_else(|e| panic!("{shexc}: {e}"));
            let again = ShExFormatter::default().without_colors().format_schema(&again);
            let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
            assert_eq!(words(&again), words(&shexc));
        }
    }

    /// `@~` needs a language tag, and `.` does not.
    #[test]
    fn language_ranges_without_a_language_roundtrip() {
        let base = iri!("http://example.org/");
        for (range, printed, stem) in [
            ("[ @~ ]", "[ @~ ]", "\"stem\":\"\""),
            ("[ @~ - @en ]", "[ @~ -@en ]", "\"stem\":\"\""),
            ("[ . - @en~ ]", "[ . -@en~ ]", "\"stem\":{\"type\":\"Wildcard\"}"),
        ] {
            let schema =
                ShExParser::parse(&format!("<http://e.org/S> {{ <http://e.org/p> {range} }}"), None, &base).unwrap();
            let shexc = ShExFormatter::default().without_colors().format_schema(&schema);
            assert!(shexc.contains(printed), "{range}: {shexc}");
            assert_eq!(ShExParser::parse(&shexc, None, &base).unwrap(), schema, "{shexc}");

            let json = serde_json::to_string(&schema).unwrap();
            assert!(json.contains(stem), "{range}: {json}");
            assert_eq!(
                serde_json::from_str::<Schema>(&json).unwrap().shapes(),
                schema.shapes(),
                "{json}"
            );
        }
    }
}

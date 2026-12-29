use rudof_iri::IriS;
use rudof_rdf::rdf_core::vocabs::{RdfVocabulary, SparqlVocab};
use std::fmt::{Display, Formatter};

/// How an expression of SPARQL writes a function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Syntax {
    Call(&'static str),
    Infix(&'static str),
    Prefix(&'static str),
}

/// Each function has its local name in the namespace, its syntax in SPARQL, and the lowest and the
/// highest number of arguments.
macro_rules! sparql_functions {
    ($($variant:ident => $name:literal, $kind:ident($syntax:literal), $min:literal, $max:expr;)*) => {
        /// A function or an operator of SPARQL, in the namespace `http://www.w3.org/ns/sparql#`. The
        /// list parameter functions of SHACL 1.2 node expressions are these ones.
        ///
        /// https://www.w3.org/TR/shacl12-node-expr/#ListParameterFunctions
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum SparqlFunction {
            $($variant,)*
        }

        impl SparqlFunction {
            /// The function with a local name, such as `isTriple`.
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant),)*
                    _ => None,
                }
            }

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                }
            }

            fn syntax(self) -> Syntax {
                match self {
                    $(Self::$variant => Syntax::$kind($syntax),)*
                }
            }

            /// The lowest and the highest number of arguments.
            pub fn arity(self) -> (usize, Option<usize>) {
                match self {
                    $(Self::$variant => ($min, $max),)*
                }
            }
        }
    };
}

sparql_functions! {
    Bound => "bound", Call("BOUND"), 1, Some(1);
    If => "if", Call("IF"), 3, Some(3);
    Coalesce => "coalesce", Call("COALESCE"), 1, None;
    LogicalAnd => "logical-and", Infix("&&"), 2, Some(2);
    LogicalOr => "logical-or", Infix("||"), 2, Some(2);
    LogicalNot => "logical-not", Prefix("!"), 1, Some(1);
    Equals => "equals", Infix("="), 2, Some(2);
    NotEquals => "not-equals", Infix("!="), 2, Some(2);
    LessThan => "less-than", Infix("<"), 2, Some(2);
    GreaterThan => "greater-than", Infix(">"), 2, Some(2);
    LessThanOrEqual => "less-than-or-equal", Infix("<="), 2, Some(2);
    GreaterThanOrEqual => "greater-than-or-equal", Infix(">="), 2, Some(2);
    Plus => "plus", Infix("+"), 2, Some(2);
    Subtract => "subtract", Infix("-"), 2, Some(2);
    Multiply => "multiply", Infix("*"), 2, Some(2);
    Divide => "divide", Infix("/"), 2, Some(2);
    UnaryPlus => "unary-plus", Prefix("+"), 1, Some(1);
    UnaryMinus => "unary-minus", Prefix("-"), 1, Some(1);
    SameTerm => "sameTerm", Call("sameTerm"), 2, Some(2);
    SameValue => "sameValue", Infix("="), 2, Some(2);
    IsIri => "isIRI", Call("isIRI"), 1, Some(1);
    IsUri => "isURI", Call("isURI"), 1, Some(1);
    IsBlank => "isBlank", Call("isBLANK"), 1, Some(1);
    IsLiteral => "isLiteral", Call("isLITERAL"), 1, Some(1);
    IsNumeric => "isNumeric", Call("isNUMERIC"), 1, Some(1);
    IsTriple => "isTriple", Call("isTRIPLE"), 1, Some(1);
    Triple => "triple", Call("TRIPLE"), 3, Some(3);
    Subject => "subject", Call("SUBJECT"), 1, Some(1);
    Predicate => "predicate", Call("PREDICATE"), 1, Some(1);
    Object => "object", Call("OBJECT"), 1, Some(1);
    Str => "str", Call("STR"), 1, Some(1);
    Lang => "lang", Call("LANG"), 1, Some(1);
    LangDir => "langdir", Call("LANGDIR"), 1, Some(1);
    HasLang => "hasLang", Call("hasLANG"), 1, Some(1);
    HasLangDir => "hasLangdir", Call("hasLANGDIR"), 1, Some(1);
    LangMatches => "langMatches", Call("LANGMATCHES"), 2, Some(2);
    Datatype => "datatype", Call("DATATYPE"), 1, Some(1);
    Iri => "iri", Call("IRI"), 1, Some(1);
    Uri => "uri", Call("URI"), 1, Some(1);
    BNode => "bnode", Call("BNODE"), 0, Some(1);
    StrDt => "strdt", Call("STRDT"), 2, Some(2);
    StrLang => "strlang", Call("STRLANG"), 2, Some(2);
    StrLangDir => "strlangdir", Call("STRLANGDIR"), 3, Some(3);
    Uuid => "uuid", Call("UUID"), 0, Some(0);
    StrUuid => "struuid", Call("STRUUID"), 0, Some(0);
    StrLen => "strlen", Call("STRLEN"), 1, Some(1);
    Substr => "substr", Call("SUBSTR"), 2, Some(3);
    UCase => "ucase", Call("UCASE"), 1, Some(1);
    LCase => "lcase", Call("LCASE"), 1, Some(1);
    StrStarts => "strstarts", Call("STRSTARTS"), 2, Some(2);
    StrEnds => "strends", Call("STRENDS"), 2, Some(2);
    Contains => "contains", Call("CONTAINS"), 2, Some(2);
    StrBefore => "strbefore", Call("STRBEFORE"), 2, Some(2);
    StrAfter => "strafter", Call("STRAFTER"), 2, Some(2);
    EncodeForUri => "encode-for-uri", Call("ENCODE_FOR_URI"), 1, Some(1);
    Concat => "concat", Call("CONCAT"), 0, None;
    Regex => "regex", Call("REGEX"), 2, Some(3);
    Replace => "replace", Call("REPLACE"), 3, Some(4);
    Abs => "abs", Call("ABS"), 1, Some(1);
    Round => "round", Call("ROUND"), 1, Some(1);
    Ceil => "ceil", Call("CEIL"), 1, Some(1);
    Floor => "floor", Call("FLOOR"), 1, Some(1);
    Rand => "rand", Call("RAND"), 0, Some(0);
    Now => "now", Call("NOW"), 0, Some(0);
    Year => "year", Call("YEAR"), 1, Some(1);
    Month => "month", Call("MONTH"), 1, Some(1);
    Day => "day", Call("DAY"), 1, Some(1);
    Hours => "hours", Call("HOURS"), 1, Some(1);
    Minutes => "minutes", Call("MINUTES"), 1, Some(1);
    Seconds => "seconds", Call("SECONDS"), 1, Some(1);
    Timezone => "timezone", Call("TIMEZONE"), 1, Some(1);
    Tz => "tz", Call("TZ"), 1, Some(1);
    Md5 => "md5", Call("MD5"), 1, Some(1);
    Sha1 => "sha1", Call("SHA1"), 1, Some(1);
    Sha256 => "sha256", Call("SHA256"), 1, Some(1);
    Sha384 => "sha384", Call("SHA384"), 1, Some(1);
    Sha512 => "sha512", Call("SHA512"), 1, Some(1);
}

impl SparqlFunction {
    /// The function that an IRI denotes.
    pub fn from_iri(iri: &str) -> Option<Self> {
        iri.strip_prefix(SparqlVocab::BASE).and_then(Self::from_name)
    }

    pub fn iri(self) -> IriS {
        IriS::new_unchecked(&format!("{}{}", SparqlVocab::BASE, self.name()))
    }

    pub fn accepts(self, arguments: usize) -> bool {
        let (min, max) = self.arity();
        arguments >= min && max.is_none_or(|max| arguments <= max)
    }

    /// The expression of SPARQL that applies the function to its arguments. Their number must be one
    /// that the function [accepts](Self::accepts).
    pub fn to_sparql(self, arguments: &[String]) -> String {
        match self.syntax() {
            Syntax::Call(name) => format!("{name}({})", arguments.join(", ")),
            Syntax::Infix(operator) => arguments.join(&format!(" {operator} ")),
            Syntax::Prefix(operator) => format!("{operator} {}", arguments.join(" ")),
        }
    }
}

impl Display for SparqlFunction {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "sparql:{}", self.name())
    }
}

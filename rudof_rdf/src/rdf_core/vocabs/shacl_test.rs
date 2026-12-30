use crate::rdf_core::vocabs::RdfVocabulary;
use crate::vocab_term;

pub struct ShaclTestVocab;

impl RdfVocabulary for ShaclTestVocab {
    const BASE: &'static str = "http://www.w3.org/ns/shacl-test#";
}

vocab_term!(ShaclTestVocab, SHT_DATA_GRAPH, "dataGraph");
vocab_term!(ShaclTestVocab, SHT_SHAPES_GRAPH, "shapesGraph");
vocab_term!(ShaclTestVocab, SHT_FAILURE, "Failure");
vocab_term!(ShaclTestVocab, SHT_VALIDATE, "Validate");
vocab_term!(ShaclTestVocab, SHT_INFER, "Infer");
vocab_term!(ShaclTestVocab, SHT_EVAL_NODE_EXPR, "EvalNodeExpr");
vocab_term!(ShaclTestVocab, SHT_EVAL_ORDER, "EvalOrder");
vocab_term!(ShaclTestVocab, SHT_ORDERING_CONTEXT, "orderingContext");
vocab_term!(ShaclTestVocab, SHT_PRESENTATION_ORDER, "PresentationOrder");
vocab_term!(ShaclTestVocab, SHT_ROLE_PRECEDENCE, "RolePrecedence");
vocab_term!(ShaclTestVocab, SHT_TABLE_COLUMN_ORDER, "TableColumnOrder");
vocab_term!(ShaclTestVocab, SHT_NODE_SHAPE, "nodeShape");
vocab_term!(ShaclTestVocab, SHT_PROPERTY_SHAPE, "propertyShape");
vocab_term!(ShaclTestVocab, SHT_PROPERTY_ROLE, "propertyRole");
vocab_term!(ShaclTestVocab, SHT_GROUP, "group");
vocab_term!(ShaclTestVocab, SHT_MEMBERS, "members");
vocab_term!(ShaclTestVocab, SHT_APPROVED, "approved");
vocab_term!(ShaclTestVocab, SHT_NODE_EXPR, "nodeExpr");
vocab_term!(ShaclTestVocab, SHT_FOCUS_NODE, "focusNode");
vocab_term!(ShaclTestVocab, SHT_IGNORE_ORDER, "ignoreOrder");
vocab_term!(ShaclTestVocab, SHT_SCOPE_PREFIX, "scope-");

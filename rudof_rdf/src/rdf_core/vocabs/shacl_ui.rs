use crate::rdf_core::vocabs::RdfVocabulary;
use crate::vocab_term;

/// The vocabulary of SHACL 1.2 UI.
pub struct ShaclUiVocab;

impl RdfVocabulary for ShaclUiVocab {
    const BASE: &'static str = "http://www.w3.org/ns/shacl-ui/";
}

vocab_term!(ShaclUiVocab, SHUI_DEFAULT_ORDER, "defaultOrder");
vocab_term!(ShaclUiVocab, SHUI_PARENT_GROUP, "parentGroup");
vocab_term!(ShaclUiVocab, SHUI_PROPERTY_ROLE, "propertyRole");

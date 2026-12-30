use crate::TestSuiteError;
use crate::manifest::{Manifest, ManifestEntry, ManifestGraph};
use oxrdf::{NamedNode, NamedOrBlankNode, Term};
use rudof_rdf::rdf_core::RDFError;
use rudof_rdf::rdf_core::vocabs::{ShaclTestVocab, TestManifestVocab};
use shacl::ui::{UiItem, presentation_order, role_precedence, table_columns};

/// A manifest for `sht:EvalOrder` tests
pub type OrderManifest = Manifest<OrderTest>;

/// One `sht:EvalOrder` test case
pub struct OrderTest {
    pub context: OrderingContext,
    pub expected: Vec<UiItem<Term>>,
}

/// The order that a test evaluates
pub enum OrderingContext {
    Presentation { node_shape: Term },
    RolePrecedence { node_shape: Term, role: Term },
    TableColumns { property_shape: Term },
}

impl ManifestEntry for OrderTest {
    fn parse(manifest: &mut ManifestGraph, entry: NamedOrBlankNode) -> Result<Self, TestSuiteError> {
        let action: NamedOrBlankNode = manifest
            .required_value(&entry, &TestManifestVocab::mf_action().into())?
            .try_into()?;
        let argument = |property: NamedNode| manifest.required_value(&action, &property);

        let context = argument(ShaclTestVocab::sht_ordering_context().into())?;
        let context_iri = match &context {
            Term::NamedNode(iri) => iri.as_str(),
            _ => "",
        };
        let context = match context_iri {
            ShaclTestVocab::SHT_PRESENTATION_ORDER => OrderingContext::Presentation {
                node_shape: argument(ShaclTestVocab::sht_node_shape().into())?,
            },
            ShaclTestVocab::SHT_ROLE_PRECEDENCE => OrderingContext::RolePrecedence {
                node_shape: argument(ShaclTestVocab::sht_node_shape().into())?,
                role: argument(ShaclTestVocab::sht_property_role().into())?,
            },
            ShaclTestVocab::SHT_TABLE_COLUMN_ORDER => OrderingContext::TableColumns {
                property_shape: argument(ShaclTestVocab::sht_property_shape().into())?,
            },
            _ => {
                return Err(TestSuiteError::Validation(format!(
                    "unknown sht:orderingContext {context}"
                )));
            },
        };

        let result = manifest.required_value(&entry, &TestManifestVocab::mf_result().into())?;
        Ok(Self {
            context,
            expected: items(manifest, result)?,
        })
    }
}

/// The items of the list `head`. A blank node with `sht:group` is a group
fn items(manifest: &ManifestGraph, head: Term) -> Result<Vec<UiItem<Term>>, TestSuiteError> {
    let mut items = Vec::new();
    for member in manifest.list(head)? {
        let group = match &member {
            Term::BlankNode(entry) => {
                let entry = entry.clone().into();
                let group = manifest.value(&entry, &ShaclTestVocab::sht_group().into())?;
                group.map(|group| (entry, group))
            },
            _ => None,
        };
        items.push(match group {
            Some((entry, group)) => {
                let members = manifest.required_value(&entry, &ShaclTestVocab::sht_members().into())?;
                UiItem::Group {
                    group,
                    members: self::items(manifest, members)?,
                }
            },
            None => UiItem::Property(member),
        });
    }
    Ok(items)
}

impl OrderManifest {
    /// The order that rudof gives for the shapes graph of the test, which is its file
    pub fn evaluate(&self, test: &OrderTest) -> Result<Vec<UiItem<Term>>, RDFError> {
        let shapes = self.graph().store();
        let properties = match &test.context {
            OrderingContext::Presentation { node_shape } => return presentation_order(shapes, node_shape),
            OrderingContext::RolePrecedence { node_shape, role } => role_precedence(shapes, node_shape, role)?,
            OrderingContext::TableColumns { property_shape } => table_columns(shapes, property_shape)?,
        };
        Ok(properties.into_iter().map(UiItem::Property).collect())
    }
}

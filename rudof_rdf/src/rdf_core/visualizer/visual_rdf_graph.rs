use crate::rdf_core::{
    NeighsRDF, RDFError,
    term::Triple,
    visualizer::{
        PredicateNodes, RDFVisualizationConfig, VisualRDFEdge, VisualRDFNode, errors::RdfVisualizerError,
        utils::UsageCount,
    },
};

use crate::rdf_core::vocabs::RdfVocab;
use rudof_viz::{
    ArrowStyle, BoxId, Color, Connector, ConnectorKind, Diagram, DiagramBox, DiagramRenderer, DiagramScope, GroupParts,
    LineStyle, Shape, TripleParts, backends::plantuml::PlantUmlBackend,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Display;
use std::io::Write;

/// A visual representation of an RDF graph that can be converted to a technology-agnostic
/// [`Diagram`] (and, from there, rendered by any `rudof_viz` backend; PlantUML is used directly
/// by [`VisualRDFGraph::as_plantuml`]/[`VisualRDFGraph::as_image`] for convenience).
///
/// This struct maintains mappings between RDF terms and visual nodes, tracks usage
/// counts for different roles (subject, predicate, object), and manages the edges
/// between nodes for visualization purposes.
pub struct VisualRDFGraph {
    /// Counter for generating unique node IDs
    node_counter: usize,
    /// Mapping from visual nodes to their unique IDs
    nodes_map: HashMap<VisualRDFNode, NodeId>,
    /// Usage counts for each node in different contexts
    usage_count: HashMap<VisualRDFNode, UsageCount>,
    /// Set of edges between nodes in the graph
    edges: HashSet<(NodeId, VisualRDFEdge, NodeId)>,
    /// Configuration for visualization styling and behavior
    config: RDFVisualizationConfig,
    /// The named graphs of the dataset whose default graph is this graph
    named_graphs: Vec<(VisualRDFNode, VisualRDFGraph)>,
}

impl VisualRDFGraph {
    /// Creates a new empty visual RDF graph with the given configuration.
    ///
    /// # Arguments
    /// * `config` - Configuration settings for visualization
    ///
    /// # Returns
    /// * A new `VisualRDFGraph` instance
    pub fn new(config: RDFVisualizationConfig) -> Self {
        VisualRDFGraph {
            node_counter: 0,
            nodes_map: HashMap::new(),
            usage_count: HashMap::new(),
            edges: HashSet::new(),
            config,
            named_graphs: Vec::new(),
        }
    }

    /// The configuration of the visualization.
    pub fn config(&self) -> &RDFVisualizationConfig {
        &self.config
    }

    /// Creates a visual RDF graph from an RDF data source.
    ///
    /// This method iterates through all triples in the RDF source and creates
    /// corresponding visual nodes and edges.
    ///
    /// # Arguments
    /// * `rdf` - The RDF data source implementing `NeighsRDF`
    /// * `config` - Configuration for visualization
    ///
    /// # Returns
    /// * `Result<Self, RDFError>` - The constructed graph or an error
    pub fn from_rdf<R: NeighsRDF>(rdf: &R, config: RDFVisualizationConfig) -> Result<Self, RDFError> {
        let mut graph = VisualRDFGraph::new(config);
        let triples = rdf
            .triples()
            .map_err(|e| RDFError::ObtainingTriples { error: e.to_string() })?;

        // Reserve capacity based on size hint to reduce reallocations
        if let Some(upper_bound) = triples.size_hint().1 {
            graph.nodes_map.reserve(upper_bound.saturating_mul(3)); // Estimate 3 nodes per triple
            graph.usage_count.reserve(upper_bound.saturating_mul(3));
            graph.edges.reserve(upper_bound);
        }

        for triple in triples {
            let (subject, predicate, object) = triple.into_components();
            graph.create_triple(rdf, subject, predicate, object)?;
        }
        Ok(graph)
    }

    /// Adds the triples of `graph` as the named graph `name`.
    ///
    /// The diagram has a figure around them, with the node of `name` on its border. The triples of this
    /// graph, which is the default graph, can start or end at that node.
    pub fn add_named_graph<R: NeighsRDF>(&mut self, name: &R::Subject, graph: &R) -> Result<(), RDFError> {
        let mut named = VisualRDFGraph::from_rdf(graph, self.config.clone())?;
        let name = VisualRDFNode::from_subject(graph, name, &mut named)?;
        self.named_graphs.push((name, named));
        Ok(())
    }

    /// Creates a visual representation of an RDF triple in the graph.
    ///
    /// This method converts RDF subject, predicate, and object into visual nodes,
    /// creates edges between them, and updates usage counts.
    ///
    /// # Arguments
    /// * `rdf` - The RDF data source
    /// * `subject` - The subject of the triple
    /// * `predicate` - The predicate of the triple
    /// * `object` - The object of the triple
    ///
    /// # Returns
    /// * `Result<VisualRDFNode, RDFError>` - The created triple node or an error
    pub fn create_triple<R: NeighsRDF>(
        &mut self,
        rdf: &R,
        subject: R::Subject,
        predicate: R::IRI,
        object: R::Term,
    ) -> Result<VisualRDFNode, RDFError> {
        let subject_node = VisualRDFNode::from_subject(rdf, &subject, self)?;
        self.increment_usage_count_as_subject(&subject_node);
        let subject_id = self.get_or_create_node(subject_node.clone());

        let edge_node = VisualRDFNode::from_predicate(rdf, &predicate);
        self.increment_usage_count_as_predicate(&edge_node);
        let edge = VisualRDFEdge::from_iri(rdf, &predicate);

        let object_node = VisualRDFNode::from_term(rdf, &object, self)?;
        self.increment_usage_count_as_object(&object_node);
        let object_id = self.get_or_create_node(object_node.clone());
        self.edges.insert((subject_id, edge, object_id));

        Ok(VisualRDFNode::non_asserted_triple(subject_node, edge_node, object_node))
    }

    /// Creates a visual representation of an RDF triple as a term (for RDF-star).
    ///
    /// Similar to `create_triple` but handles triple terms differently,
    /// without creating edges in the visual graph.
    ///
    /// # Arguments
    /// * `rdf` - The RDF data source
    /// * `subject` - The subject of the triple
    /// * `predicate` - The predicate of the triple
    /// * `object` - The object of the triple
    ///
    /// # Returns
    /// * `Result<VisualRDFNode, RDFError>` - The created triple term node or an error
    pub fn create_triple_term<R: NeighsRDF>(
        &mut self,
        rdf: &R,
        subject: R::Subject,
        predicate: R::IRI,
        object: R::Term,
    ) -> Result<VisualRDFNode, RDFError> {
        let subject_node = VisualRDFNode::from_subject(rdf, &subject, self)?;
        self.increment_usage_count_as_subject_in_triple(&subject_node);
        self.get_or_create_node(subject_node.clone());

        let edge_node = VisualRDFNode::from_predicate(rdf, &predicate);
        self.increment_usage_count_as_predicate_in_triple(&edge_node);
        self.get_or_create_node(edge_node.clone());

        let object_node = VisualRDFNode::from_term(rdf, &object, self)?;
        self.increment_usage_count_as_object_in_triple(&object_node);
        self.get_or_create_node(object_node.clone());

        let subject_str = subject.to_string();
        let predicate_str = predicate.to_string();
        let object_str = object.to_string();
        let asserted = rdf
            .contains(&subject, &predicate, &object)
            .map_err(|e| RDFError::FailedCheckingAssertion {
                subject: subject_str.to_string(),
                predicate: predicate_str.to_string(),
                object: object_str.to_string(),
                error: e.to_string(),
            })?;
        let triple = if asserted {
            VisualRDFNode::asserted_triple(subject_node, edge_node, object_node)
        } else {
            VisualRDFNode::non_asserted_triple(subject_node, edge_node, object_node)
        };
        Ok(triple)
    }

    /// Increments the usage count for a node when used as a subject.
    ///
    /// # Arguments
    /// * `node` - The node to increment the count for
    #[inline]
    pub fn increment_usage_count_as_subject(&mut self, node: &VisualRDFNode) {
        let count = self.usage_count.entry(node.clone()).or_default();
        count.increment_as_subject();
    }

    /// Increments the usage count for a node when used as a subject in a triple term.
    ///
    /// # Arguments
    /// * `node` - The node to increment the count for
    #[inline]
    pub fn increment_usage_count_as_subject_in_triple(&mut self, node: &VisualRDFNode) {
        let count = self.usage_count.entry(node.clone()).or_default();
        count.increment_as_subject_in_triple();
    }

    /// Increments the usage count for a node when used as a predicate.
    ///
    /// # Arguments
    /// * `node` - The node to increment the count for
    #[inline]
    pub fn increment_usage_count_as_predicate(&mut self, node: &VisualRDFNode) {
        let count = self.usage_count.entry(node.clone()).or_default();
        count.increment_as_predicate();
    }

    /// Increments the usage count for a node when used as a predicate in a triple term.
    ///
    /// # Arguments
    /// * `node` - The node to increment the count for
    #[inline]
    pub fn increment_usage_count_as_predicate_in_triple(&mut self, node: &VisualRDFNode) {
        let count = self.usage_count.entry(node.clone()).or_default();
        count.increment_as_predicate_in_triple();
    }

    /// Increments the usage count for a node when used as an object.
    ///
    /// # Arguments
    /// * `node` - The node to increment the count for
    #[inline]
    pub fn increment_usage_count_as_object(&mut self, node: &VisualRDFNode) {
        let count = self.usage_count.entry(node.clone()).or_default();
        count.increment_as_object();
    }

    /// Increments the usage count for a node when used as an object in a triple term.
    ///
    /// # Arguments
    /// * `node` - The node to increment the count for
    #[inline]
    pub fn increment_usage_count_as_object_in_triple(&mut self, node: &VisualRDFNode) {
        let count = self.usage_count.entry(node.clone()).or_default();
        count.increment_as_object_in_triple();
    }

    /// Gets the ID of a node, creating it if it doesn't exist.
    ///
    /// # Arguments
    /// * `node` - The node to get or create an ID for
    ///
    /// # Returns
    /// * `NodeId` - The unique ID for the node
    pub fn get_or_create_node(&mut self, node: VisualRDFNode) -> NodeId {
        *self.nodes_map.entry(node).or_insert_with(|| {
            let id = self.node_counter;
            self.node_counter += 1;
            NodeId { id }
        })
    }

    /// Gets the ID of an existing node.
    ///
    /// # Arguments
    /// * `node` - The node to get the ID for
    ///
    /// # Returns
    /// * `Result<NodeId, RdfVisualizerError>` - The node ID or an error if not found
    pub fn get_node_id(&self, node: &VisualRDFNode) -> Result<NodeId, RdfVisualizerError> {
        match self.nodes_map.get(node) {
            Some(id) => Ok(*id),
            None => Err(RdfVisualizerError::NodeNotFound { node: node.clone() }),
        }
    }

    /// Builds the technology-agnostic [`Diagram`] for this graph and its named graphs.
    ///
    /// Each named graph is a [`Shape::Group`] box around its triples, with its name on the border. A
    /// node has one box in each graph that has it, so an arrow always shows the graph of its triple.
    pub fn to_diagram(&self) -> Result<Diagram, RdfVisualizerError> {
        let mut diagram = self.graph_diagram()?;
        if self.named_graphs.is_empty() {
            return Ok(diagram);
        }
        let blank_nodes = self.shared_blank_nodes();
        label_blank_nodes(&mut diagram, self, 0, &blank_nodes);
        let nesting = diagram.nesting();

        let mut offsets = Vec::new();
        let mut names = Vec::new();
        for (name, graph) in &self.named_graphs {
            let inner = graph.graph_diagram()?;
            let members: Vec<BoxId> = inner
                .boxes()
                .map(DiagramBox::id)
                .filter(|id| inner.host(*id).is_none())
                .collect();
            let offset = diagram.append(inner);
            label_blank_nodes(&mut diagram, graph, offset, &blank_nodes);
            let members = members.into_iter().map(|id| BoxId::new(id.as_usize() + offset));
            let figure = diagram.next_id();
            let parts = GroupParts::new(members).with_outline(self.config.named_graph_outline());
            let title = match name {
                VisualRDFNode::BlankNode { label } => blank_nodes.get(label.as_str()).map_or(" ", String::as_str),
                _ => iri_of(name).map_or(" ", |(_, label)| label),
            };
            diagram.add_box(DiagramBox::group(figure, title, parts).with_stereotype("named_graph"));
            offsets.push((graph, offset));

            // The box of the name in the default graph goes to the border, if it is not a part of another box
            let in_default = self.box_of(&diagram, name, 0);
            let movable = in_default.filter(|id| {
                let is_plain = |b: &DiagramBox| !b.is_container() && b.shape() != Shape::Text;
                nesting.parent(*id).is_none()
                    && diagram.host(*id).is_none()
                    && diagram.get_box(*id).is_some_and(is_plain)
            });
            let name_id = movable.unwrap_or_else(|| diagram.next_id());
            let name_box = border_box(
                name,
                name_id,
                title,
                self.config.graph_name_shape(),
                "graph_name",
                figure,
            );
            if movable.is_some() {
                diagram.change_box(name_id, |_| name_box);
            } else {
                diagram.add_box(name_box);
                in_default
                    .into_iter()
                    .for_each(|id| diagram.add_connector(same_node(id, name_id)));
            }
            names.push((name, name_id));
        }
        for (name, name_id) in names {
            for (graph, offset) in &offsets {
                if let Some(id) = graph.box_of(&diagram, name, *offset) {
                    diagram.add_connector(same_node(id, name_id));
                }
            }
        }
        Ok(diagram)
    }

    /// The box of `node` in `diagram`, where the ids of this graph start at `offset`.
    fn box_of(&self, diagram: &Diagram, node: &VisualRDFNode, offset: usize) -> Option<BoxId> {
        let id = self.nodes_map.get(node)?;
        let id = *self.merged_reifiers().get(id).unwrap_or(id);
        let id = BoxId::new(id.as_usize() + offset);
        diagram.get_box(id).map(DiagramBox::id)
    }

    /// The text of the blank nodes that have a box in several graphs, by label. The other blank nodes
    /// have no text.
    fn shared_blank_nodes(&self) -> BTreeMap<&str, String> {
        let mut graphs: BTreeMap<&str, HashSet<usize>> = BTreeMap::new();
        let named = self.named_graphs.iter().map(|(_, graph)| graph);
        for (i, graph) in std::iter::once(self).chain(named).enumerate() {
            let names = graph.named_graphs.iter().map(|(name, _)| name);
            for node in graph.nodes_map.keys().chain(names) {
                if let VisualRDFNode::BlankNode { label } = node {
                    graphs.entry(label).or_default().insert(i);
                }
            }
        }
        let shared = graphs.into_iter().filter(|(_, graphs)| graphs.len() > 1);
        shared
            .zip(1..)
            .map(|((label, _), i)| (label, format!("_:b{i}")))
            .collect()
    }

    /// Builds the [`Diagram`] for this graph, without its named graphs: one box per visualized node
    /// (see [`Self::show_node`]), one connector per RDF edge, and one connector per
    /// subject/predicate/object role for every triple term.
    ///
    /// If [`RDFVisualizationConfig::embed_triple_terms`] is set, a triple term is one
    /// [`Shape::Triple`] box instead, unless its predicate is the subject of other triples.
    fn graph_diagram(&self) -> Result<Diagram, RdfVisualizerError> {
        if self.config.embed_triple_terms() {
            return self.to_embedded_diagram();
        }
        let mut diagram = Diagram::new().with_style_sheet(self.config.style_sheet());
        let merged = self.merged_reifiers();
        let predicates = self.predicate_ids();

        for (node, node_id) in &self.nodes_map {
            if merged.contains_key(node_id) {
                continue;
            }
            if let Some((url, label)) = iri_of(node)
                && let Some(predicate_id) = predicates.get(url)
            {
                if predicate_id == node_id {
                    diagram.add_box(predicate_box(*node_id, label, url));
                }
                continue;
            }
            if let Some(b) = self.diagram_box(node, *node_id, self.show_node(node)) {
                diagram.add_box(b);
            }
        }

        add_edges(&mut diagram, &self.visible_edges(&merged), &predicates);

        for (node, node_id) in &self.nodes_map {
            match node {
                VisualRDFNode::NonAssertedTriple(subj, pred, obj) | VisualRDFNode::AssertedTriple(subj, pred, obj) => {
                    self.add_triple_term_connectors(&mut diagram, &predicates, node_id, subj, pred, obj)?;
                },
                _ => {},
            }
        }

        Ok(diagram)
    }

    /// The diagram with embedded triple terms. It draws only the nodes that an edge or a triple
    /// term that is not embedded needs.
    ///
    /// A triple box holds the same subject and object boxes as the rest of the diagram, so every
    /// node is drawn once, and an asserted triple term is drawn once, as the arrow of its box.
    fn to_embedded_diagram(&self) -> Result<Diagram, RdfVisualizerError> {
        let mut diagram = Diagram::new().with_style_sheet(self.config.style_sheet());
        let with_own_box = self.iris_with_own_box();
        let predicates = self.predicate_ids();
        let ids: HashMap<NodeId, &VisualRDFNode> = self.nodes_map.iter().map(|(n, id)| (*id, n)).collect();
        let attached = self.attached_reifiers(&with_own_box);
        let mut merged = self.merged_reifiers();
        merged.retain(|reifier, _| !attached.contains_key(reifier));
        let mut edges = self.visible_edges(&merged);
        edges.retain(|(source, edge, _)| !(*edge == VisualRDFEdge::Reifies && attached.contains_key(source)));

        let mut pending: Vec<NodeId> = edges.iter().flat_map(|(s, _, t)| [*s, *t]).collect();
        pending.extend(
            attached
                .iter()
                .flat_map(|(reifier, triple_term)| [*reifier, *triple_term]),
        );
        let mut drawn: HashSet<NodeId> = HashSet::new();
        let mut boxes: Vec<(NodeId, DiagramBox)> = Vec::new();
        // The asserted triples that the arrow of a triple box draws.
        let mut drawn_edges: HashSet<(NodeId, VisualRDFEdge, NodeId)> = HashSet::new();
        while let Some(node_id) = pending.pop() {
            if !drawn.insert(node_id) {
                continue;
            }
            let node = ids[&node_id];
            match node {
                VisualRDFNode::NonAssertedTriple(subj, pred, obj) | VisualRDFNode::AssertedTriple(subj, pred, obj) => {
                    if self.can_embed(node, &with_own_box) {
                        let (s, o) = (self.get_node_id(subj)?, self.get_node_id(obj)?);
                        pending.extend([s, o]);
                        if let VisualRDFNode::AssertedTriple(..) = node {
                            drawn_edges.insert((s, edge_of_predicate(pred), o));
                        }
                        boxes.push((
                            node_id,
                            self.triple_box(node, to_box_id(node_id), to_box_id(s), to_box_id(o)),
                        ));
                    } else {
                        boxes.push((node_id, self.triple_term_box(node, node_id)));
                        self.add_triple_term_connectors(&mut diagram, &predicates, &node_id, subj, pred, obj)?;
                        pending.extend([self.get_node_id(subj)?, self.get_node_id(obj)?]);
                        pending.push(self.predicate_id(pred, &predicates)?);
                    }
                },
                _ => {
                    if let Some(triple_term) = attached.get(&node_id) {
                        boxes.push((node_id, self.reifier_box(node, node_id, *triple_term)));
                    } else if let Some((url, label)) = iri_of(node).filter(|(url, _)| predicates.contains_key(url)) {
                        boxes.push((node_id, predicate_box(node_id, label, url)));
                    } else if let Some(b) = node.to_diagram_box(node_id, true) {
                        boxes.push((node_id, b));
                    }
                },
            }
        }
        // Backends that can only nest boxes give a shared node to the first triple box. Asserted
        // triple terms go first, because their boxes then draw their asserted triples. The ids
        // depend on the order of the triples in the store, so the boxes are sorted by content.
        boxes.sort_by_cached_key(|(id, _)| {
            let node = ids[id];
            let rank = match node {
                VisualRDFNode::AssertedTriple(..) => 0,
                VisualRDFNode::NonAssertedTriple(..) => 1,
                _ => 2,
            };
            (rank, format!("{node:?}"))
        });
        for (_, b) in boxes {
            diagram.add_box(b);
        }
        edges.retain(|edge| !drawn_edges.contains(edge));
        add_edges(&mut diagram, &edges, &predicates);
        Ok(diagram)
    }

    /// The nodes of the predicates that [`RDFVisualizationConfig::predicate_nodes`] draws as nodes,
    /// by IRI. An IRI has one node for all its roles.
    fn predicate_ids(&self) -> HashMap<&str, NodeId> {
        let mode = self.config.predicate_nodes();
        if mode == PredicateNodes::None {
            return HashMap::new();
        }
        let mut described: HashMap<&str, NodeId> = HashMap::new();
        let mut in_triple_terms: HashMap<&str, NodeId> = HashMap::new();
        for (node, id) in &self.nodes_map {
            if let Some((url, _)) = iri_of(node) {
                match node {
                    VisualRDFNode::Iri { .. } => described.insert(url, *id),
                    _ => in_triple_terms.insert(url, *id),
                };
            }
        }
        let edges = self.edges.iter().map(|(_, edge, _)| edge.url());
        let urls: BTreeSet<&str> = edges.chain(in_triple_terms.keys().copied()).collect();
        // The predicates that are only in the edges have no node yet
        let new_ids = (self.node_counter..).map(|id| NodeId { id });
        urls.into_iter()
            .zip(new_ids)
            .filter_map(|(url, new_id)| match described.get(url) {
                Some(id) => Some((url, *id)),
                None if mode == PredicateNodes::All => Some((url, *in_triple_terms.get(url).unwrap_or(&new_id))),
                None => None,
            })
            .collect()
    }

    /// The node of the predicate `pred` of a triple term that is not embedded.
    fn predicate_id(
        &self,
        pred: &VisualRDFNode,
        predicates: &HashMap<&str, NodeId>,
    ) -> Result<NodeId, RdfVisualizerError> {
        match iri_of(pred).and_then(|(url, _)| predicates.get(url)) {
            Some(id) => Ok(*id),
            None => self.get_node_id(pred),
        }
    }

    /// The small box of a reifier on the border of `triple_term`.
    fn reifier_box(&self, node: &VisualRDFNode, id: NodeId, triple_term: NodeId) -> DiagramBox {
        let title = if let VisualRDFNode::Iri { label, .. } = node {
            label
        } else {
            " "
        };
        let shape = self.config.reifier_shape();
        border_box(node, to_box_id(id), title, shape, "reifier", to_box_id(triple_term))
    }

    /// The triple terms that each node reifies.
    fn reified(&self) -> HashMap<NodeId, Vec<NodeId>> {
        let mut reified: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
        for (source, _, target) in self.edges.iter().filter(|(_, edge, _)| *edge == VisualRDFEdge::Reifies) {
            reified.entry(*source).or_default().push(*target);
        }
        reified
    }

    /// The reifiers that [`RDFVisualizationConfig::attach_reifiers`] draws on the border of the triple
    /// term that they reify, mapped to that triple term. The triple term must be a compound box. A
    /// reifier has only one place, so it reifies one triple term and is not inside a triple term.
    fn attached_reifiers(&self, with_own_box: &HashSet<&str>) -> HashMap<NodeId, NodeId> {
        if !self.config.attach_reifiers() {
            return HashMap::new();
        }
        let ids: HashMap<NodeId, &VisualRDFNode> = self.nodes_map.iter().map(|(n, id)| (*id, n)).collect();
        self.reified()
            .into_iter()
            .filter_map(|(reifier, targets)| match targets.as_slice() {
                [triple_term] => Some((reifier, *triple_term)),
                _ => None,
            })
            .filter(|(reifier, triple_term)| {
                self.can_embed(ids[triple_term], with_own_box)
                    && !self.usage_count.get(ids[reifier]).is_some_and(UsageCount::in_triple)
            })
            .collect()
    }

    /// The reifiers that [`RDFVisualizationConfig::merge_reifiers`] draws as the box of the triple
    /// term that they reify, mapped to that triple term. A reifier is merged if it reifies only
    /// that triple term, is its only reifier, has other triples and is not inside a triple term.
    /// Otherwise the box would stand for more than one node, or lose some of its triples.
    fn merged_reifiers(&self) -> HashMap<NodeId, NodeId> {
        if !self.config.merge_reifiers() {
            return HashMap::new();
        }
        let ids: HashMap<NodeId, &VisualRDFNode> = self.nodes_map.iter().map(|(n, id)| (*id, n)).collect();
        let is_triple_term = |id: &NodeId| {
            matches!(
                ids.get(id),
                Some(VisualRDFNode::NonAssertedTriple(..) | VisualRDFNode::AssertedTriple(..))
            )
        };

        let mut reifiers: HashMap<NodeId, usize> = HashMap::new();
        let mut triples: HashMap<NodeId, usize> = HashMap::new();
        for (source, edge, target) in &self.edges {
            if *edge == VisualRDFEdge::Reifies {
                *reifiers.entry(*target).or_default() += 1;
            } else {
                *triples.entry(*source).or_default() += 1;
                *triples.entry(*target).or_default() += 1;
            }
        }

        self.reified()
            .into_iter()
            .filter_map(|(reifier, targets)| match targets.as_slice() {
                [triple_term] if is_triple_term(triple_term) => Some((reifier, *triple_term)),
                _ => None,
            })
            .filter(|(reifier, triple_term)| {
                reifiers[triple_term] == 1
                    && triples.contains_key(reifier)
                    && !is_triple_term(reifier)
                    && !self.usage_count.get(ids[reifier]).is_some_and(UsageCount::in_triple)
            })
            .collect()
    }

    /// The edges to draw, with each merged reifier replaced by its triple term, and without the
    /// `rdf:reifies` edges of the merged reifiers.
    fn visible_edges(&self, merged: &HashMap<NodeId, NodeId>) -> HashSet<(NodeId, VisualRDFEdge, NodeId)> {
        let swap = |id: &NodeId| *merged.get(id).unwrap_or(id);
        self.edges
            .iter()
            .filter(|(source, edge, _)| !(*edge == VisualRDFEdge::Reifies && merged.contains_key(source)))
            .map(|(source, edge, target)| (swap(source), edge.clone(), swap(target)))
            .collect()
    }

    /// The [`Shape::Triple`] box `id` of the triple term `node`, with the given subject and
    /// object boxes.
    fn triple_box(&self, node: &VisualRDFNode, id: BoxId, subj: BoxId, obj: BoxId) -> DiagramBox {
        let (VisualRDFNode::NonAssertedTriple(_, pred, _) | VisualRDFNode::AssertedTriple(_, pred, _)) = node else {
            return DiagramBox::new(id, Shape::Rectangle, " ");
        };
        let (predicate, href) = match pred.as_ref() {
            VisualRDFNode::Predicate { label, url } => (label.clone(), url.clone()),
            _ => (self.config.reifies_label().clone(), RdfVocab::RDF_REIFIES.to_owned()),
        };
        let (outline, stereotype) = match node {
            VisualRDFNode::AssertedTriple(..) => (self.config.asserted_triple_term_outline(), "asserted_triple_term"),
            _ => (
                self.config.non_asserted_triple_term_outline(),
                "non_asserted_triple_term",
            ),
        };
        let parts = TripleParts::new(subj, predicate, obj)
            .with_predicate_href(href)
            .with_outline(outline);
        DiagramBox::triple(id, parts).with_stereotype(stereotype)
    }

    /// The URLs of the IRIs that need their own box if they are the predicate of a triple term: the
    /// subjects of asserted triples. If predicates can be nodes, also the other subjects and objects.
    fn iris_with_own_box(&self) -> HashSet<&str> {
        let any_role = self.config.predicate_nodes() != PredicateNodes::None;
        self.usage_count
            .iter()
            .filter_map(|(node, count)| match node {
                VisualRDFNode::Iri { url, .. } if any_role || count.as_subject() > 0 => Some(url.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Whether `node` is a triple term that can be one compound box: its predicate, and the
    /// predicates of the triple terms inside it, do not need their own box.
    fn can_embed(&self, node: &VisualRDFNode, with_own_box: &HashSet<&str>) -> bool {
        match node {
            VisualRDFNode::NonAssertedTriple(subj, pred, obj) | VisualRDFNode::AssertedTriple(subj, pred, obj) => {
                let predicate_url = match pred.as_ref() {
                    VisualRDFNode::Predicate { url, .. } => url.as_str(),
                    _ => RdfVocab::RDF_REIFIES,
                };
                !with_own_box.contains(predicate_url)
                    && [subj, obj].iter().all(|part| match part.as_ref() {
                        VisualRDFNode::NonAssertedTriple(..) | VisualRDFNode::AssertedTriple(..) => {
                            self.can_embed(part, with_own_box)
                        },
                        _ => true,
                    })
            },
            _ => false,
        }
    }

    /// The box of `node`. A triple term gets the shape that the configuration sets.
    fn diagram_box(&self, node: &VisualRDFNode, node_id: NodeId, show_if_predicate: bool) -> Option<DiagramBox> {
        match node {
            VisualRDFNode::NonAssertedTriple(..) | VisualRDFNode::AssertedTriple(..) => {
                Some(self.triple_term_box(node, node_id))
            },
            _ => node.to_diagram_box(node_id, show_if_predicate),
        }
    }

    /// The box of a triple term that is not embedded: a cloud or a rectangle, as configured.
    fn triple_term_box(&self, node: &VisualRDFNode, node_id: NodeId) -> DiagramBox {
        let (shape, stereotype) = match node {
            VisualRDFNode::AssertedTriple(..) => (self.config.asserted_triple_shape(), "asserted"),
            _ => (self.config.unasserted_triple_shape(), "non_asserted"),
        };
        let shape = match shape {
            Shape::Cloud => Shape::Cloud,
            _ => Shape::Rectangle,
        };
        DiagramBox::new(to_box_id(node_id), shape, " ").with_stereotype(stereotype)
    }

    /// Adds the three fan-out connectors (subject/predicate/object) from a triple-term box to
    /// its constituent nodes.
    fn add_triple_term_connectors(
        &self,
        diagram: &mut Diagram,
        predicates: &HashMap<&str, NodeId>,
        triple_id: &NodeId,
        subj: &VisualRDFNode,
        pred: &VisualRDFNode,
        obj: &VisualRDFNode,
    ) -> Result<(), RdfVisualizerError> {
        let subj_id = self.get_node_id(subj)?;
        let pred_id = self.predicate_id(pred, predicates)?;
        let obj_id = self.get_node_id(obj)?;
        diagram.add_connector(
            Connector::new(to_box_id(*triple_id), to_box_id(subj_id), ConnectorKind::Association)
                .with_label(self.config.subject_text().clone())
                .with_style(self.config.subject_arrow_style().clone()),
        );
        diagram.add_connector(
            Connector::new(to_box_id(*triple_id), to_box_id(pred_id), ConnectorKind::Association)
                .with_label(self.config.predicate_text().clone())
                .with_style(self.config.predicate_arrow_style().clone()),
        );
        diagram.add_connector(
            Connector::new(to_box_id(*triple_id), to_box_id(obj_id), ConnectorKind::Association)
                .with_label(self.config.object_text().clone())
                .with_style(self.config.object_arrow_style().clone()),
        );
        Ok(())
    }

    /// Renders this graph as PlantUML text, with the settings of `viz_config`.
    ///
    /// `mode` is currently ignored (RDF diagrams are always rendered in full), matching prior
    /// behavior.
    pub fn as_plantuml<W: Write>(
        &self,
        writer: &mut W,
        _mode: &DiagramScope,
        viz_config: &rudof_viz::VizConfig,
    ) -> Result<(), RdfVisualizerError> {
        let diagram = self.to_diagram()?;
        PlantUmlBackend::default()
            .with_config(viz_config.clone())
            .render(&diagram, writer)?;
        Ok(())
    }

    /// Renders this graph to an image using the given [`rudof_viz::VizEngine`], with the
    /// settings of `viz_config`.
    ///
    /// `mode` is currently ignored (RDF diagrams are always rendered in full), matching prior
    /// behavior. `plantuml_path` is only consulted when `engine` is `VizEngine::PlantUml`.
    /// Always fails on `wasm`, where the external renderers can't be run.
    pub fn as_image<W: Write, P: AsRef<std::path::Path>>(
        &self,
        writer: &mut W,
        image_format: rudof_viz::ImageFormat,
        _mode: &DiagramScope,
        engine: rudof_viz::VizEngine,
        viz_config: &rudof_viz::VizConfig,
        plantuml_path: P,
    ) -> Result<(), RdfVisualizerError> {
        let diagram = self.to_diagram()?;
        rudof_viz::render_image_with_config(
            &diagram,
            image_format,
            engine,
            viz_config,
            plantuml_path.as_ref(),
            writer,
        )?;
        Ok(())
    }

    /// Renders this graph as a standalone, interactive HTML page using `engine`, which must be
    /// an interactive engine (see [`rudof_viz::VizEngine::is_interactive`]), with the settings of
    /// `viz_config`.
    ///
    /// `mode` is currently ignored (RDF diagrams are always rendered in full), as in
    /// [`Self::as_image`]. Works on `wasm` too.
    pub fn as_html<W: Write>(
        &self,
        writer: &mut W,
        _mode: &DiagramScope,
        engine: rudof_viz::VizEngine,
        viz_config: &rudof_viz::VizConfig,
    ) -> Result<(), RdfVisualizerError> {
        let diagram = self.to_diagram()?;
        rudof_viz::render_html_with_config(&diagram, engine, viz_config, writer)?;
        Ok(())
    }

    /// Determines whether a node should be shown in the visualization.
    ///
    /// Some nodes (like predicates) are only shown if they appear in triple terms.
    ///
    /// # Arguments
    /// * `node` - The node to check
    ///
    /// # Returns
    /// * `bool` - True if the node should be visualized
    pub fn show_node(&self, node: &VisualRDFNode) -> bool {
        match node {
            VisualRDFNode::Predicate { .. } | VisualRDFNode::Reifies => match self.usage_count.get(node) {
                Some(usage_count) => usage_count.in_triple(),
                None => false,
            },
            // All nodes are visualized by default
            _ => true,
        }
    }
}

/// The small box of `node` on the border of the box `host`.
fn border_box(
    node: &VisualRDFNode,
    id: BoxId,
    title: &str,
    shape: &Shape,
    stereotype: &str,
    host: BoxId,
) -> DiagramBox {
    let shape = match shape {
        shape @ (Shape::Hexagon | Shape::Barrel | Shape::Ellipse | Shape::RoundedRectangle) => *shape,
        _ => Shape::Rectangle,
    };
    let b = DiagramBox::new(id, shape, title)
        .with_stereotype(stereotype)
        .with_host(host);
    match node {
        VisualRDFNode::Iri { url, .. } => b.with_href(url.clone()),
        _ => b,
    }
}

/// A dotted line between two boxes of the same node.
fn same_node(source: BoxId, target: BoxId) -> Connector {
    let style = ArrowStyle::new()
        .with_line_color(Color::Gray)
        .with_text_color(Color::Gray)
        .with_line_thickness(LineStyle::Dotted);
    Connector::new(source, target, ConnectorKind::Line).with_style(style)
}

/// Writes the texts of `blank_nodes` in the boxes of `graph`, whose ids start at `offset`.
fn label_blank_nodes(
    diagram: &mut Diagram,
    graph: &VisualRDFGraph,
    offset: usize,
    blank_nodes: &BTreeMap<&str, String>,
) {
    for (node, id) in &graph.nodes_map {
        if let VisualRDFNode::BlankNode { label } = node
            && let Some(text) = blank_nodes.get(label.as_str())
        {
            diagram.change_box(BoxId::new(id.as_usize() + offset), |b| b.with_title(text));
        }
    }
}

/// Adds the connectors of `edges`. If the predicate of an edge is a node, the edge is a line from its
/// subject to the predicate and an arrow from the predicate to its object.
fn add_edges(
    diagram: &mut Diagram,
    edges: &HashSet<(NodeId, VisualRDFEdge, NodeId)>,
    predicates: &HashMap<&str, NodeId>,
) {
    // Several triples can share a line or an arrow
    let mut lines = BTreeSet::new();
    let mut arrows = BTreeSet::new();
    for (source, edge, target) in edges {
        let (source, target) = (to_box_id(*source), to_box_id(*target));
        let Some(predicate) = predicates.get(edge.url()) else {
            diagram
                .add_connector(Connector::new(source, target, ConnectorKind::Association).with_label(edge.to_label()));
            continue;
        };
        let id = to_box_id(*predicate);
        if diagram.get_box(id).is_none() {
            diagram.add_box(predicate_box(*predicate, &edge.label(), edge.url()));
        }
        lines.insert((source, id));
        arrows.insert((id, target));
    }
    for (source, predicate) in lines {
        diagram.add_connector(Connector::new(source, predicate, ConnectorKind::Line));
    }
    for (predicate, target) in arrows {
        diagram.add_connector(Connector::new(predicate, target, ConnectorKind::Association));
    }
}

/// The box of a predicate that is a node: its name without a border, like the label of an arrow.
fn predicate_box(id: NodeId, label: &str, url: &str) -> DiagramBox {
    DiagramBox::new(to_box_id(id), Shape::Text, label).with_href(url)
}

/// The IRI and the label of a node that is an IRI or a predicate.
fn iri_of(node: &VisualRDFNode) -> Option<(&str, &str)> {
    match node {
        VisualRDFNode::Iri { label, url } | VisualRDFNode::Predicate { label, url } => Some((url, label)),
        VisualRDFNode::Reifies => Some((RdfVocab::RDF_REIFIES, "reifies")),
        _ => None,
    }
}

/// The edge of an asserted triple with the predicate `pred`.
fn edge_of_predicate(pred: &VisualRDFNode) -> VisualRDFEdge {
    match pred {
        VisualRDFNode::Predicate { label, url } => VisualRDFEdge::Iri {
            label: label.clone(),
            url: url.clone(),
        },
        _ => VisualRDFEdge::Reifies,
    }
}

fn to_box_id(node_id: NodeId) -> BoxId {
    BoxId::new(node_id.as_usize())
}

/// Unique identifier for nodes in the visual graph.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Copy)]
pub struct NodeId {
    id: usize,
}

impl NodeId {
    pub fn as_usize(&self) -> usize {
        self.id
    }
}

impl Display for NodeId {
    /// Formats the node ID as a string.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.id)
    }
}

/// Unique identifier for edges in the visual graph.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Copy)]
pub struct EdgeId {
    /// The unique numeric identifier
    id: usize,
}

impl Display for EdgeId {
    /// Formats the edge ID as a string.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.id)
    }
}

impl Display for VisualRDFGraph {
    /// Formats the visual graph for debugging and logging purposes.
    ///
    /// Shows the number of nodes and edges, plus details about each node
    /// and edge in the graph.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "VisualRDFGraph with {} nodes and {} edges",
            self.nodes_map.len(),
            self.edges.len()
        )?;
        let zero = UsageCount::new();
        for (node, id) in &self.nodes_map {
            let count = self.usage_count.get(node).unwrap_or(&zero);
            write!(f, "\nNode {id}: {node}")?;
            write!(f, "\n     count: {count}")?;
        }
        for (source, edge, target) in &self.edges {
            write!(f, "\nEdge {edge}: {source} --> {target}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rdf_core::RDFFormat;
    use crate::rdf_impl::{OxigraphInMemory, ReaderMode};

    const GRAPH: &str = r#"
        prefix : <http://example.org/>
        prefix foaf: <http://xmlns.com/foaf/0.1/>
        :alice foaf:knows :bob .
        :alice foaf:name "Alice" .
    "#;

    fn sample_graph() -> VisualRDFGraph {
        let rdf = OxigraphInMemory::from_str(GRAPH, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
        VisualRDFGraph::from_rdf(&rdf, RDFVisualizationConfig::default()).unwrap()
    }

    #[test]
    fn to_diagram_has_a_box_per_visualized_node_and_a_connector_per_edge() {
        let graph = sample_graph();
        let diagram = graph.to_diagram().unwrap();

        // :alice, :bob, foaf:knows-object-position-only? no, predicates are hidden unless in a triple term.
        // Visible boxes: :alice (uri), :bob (uri), "Alice" (literal) = 3.
        assert_eq!(diagram.boxes().count(), 3);
        assert_eq!(diagram.connectors().count(), 2);
        assert!(!diagram.style_sheet().is_empty());
    }

    #[test]
    fn as_plantuml_renders_valid_plantuml_with_uri_and_literal_stereotypes() {
        let graph = sample_graph();
        let mut out = Vec::new();
        graph
            .as_plantuml(&mut out, &DiagramScope::all(), &rudof_viz::VizConfig::default())
            .unwrap();
        let text = String::from_utf8(out).unwrap();

        assert!(text.starts_with("@startuml"));
        assert!(text.trim_end().ends_with("@enduml"));
        assert!(text.contains("<<uri>>"));
        assert!(text.contains("<<literal>>"));
        assert!(text.contains("hide stereotype"));
    }

    #[test]
    fn as_html_writes_an_interactive_page_with_each_web_engine() {
        let graph = sample_graph();
        for (engine, library) in [
            (rudof_viz::VizEngine::D3, "/d3@"),
            (rudof_viz::VizEngine::Cytoscape, "/cytoscape@"),
            (rudof_viz::VizEngine::JointJs, "/@joint/core@"),
        ] {
            let mut out = Vec::new();
            graph
                .as_html(&mut out, &DiagramScope::all(), engine, &rudof_viz::VizConfig::default())
                .unwrap();
            let html = String::from_utf8(out).unwrap();
            assert!(html.starts_with("<!DOCTYPE html>"), "{engine}");
            assert!(html.contains(library), "{engine} doesn't load {library}");
            assert!(
                html.contains("\"label\":\"\\\"Alice\\\"\""),
                "{engine} misses the literal: {html}"
            );
        }
    }

    #[test]
    fn as_html_rejects_an_engine_that_is_not_interactive() {
        let graph = sample_graph();
        let mut out = Vec::new();
        let err = graph
            .as_html(
                &mut out,
                &DiagramScope::all(),
                rudof_viz::VizEngine::GraphViz,
                &rudof_viz::VizConfig::default(),
            )
            .unwrap_err();
        assert!(err.to_string().contains("graphviz"), "{err}");
    }

    const REIFIED_GRAPH: &str = r#"
        prefix : <http://example.org/>
        prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
        :belief1 rdf:reifies <<( :alice :knows :bob )>> ;
            :since 2020 .
    "#;

    /// A predicate is only ever visualized as its own box when it appears inside a triple term
    /// (e.g. RDF-star reification, as above) — regular predicates stay hidden. This is the case
    /// that surfaced a bug where the predicate box's `href` was built from `IRI::to_string()`
    /// (which, for the oxrdf-backed IRI type, serializes with angle brackets like a Turtle term:
    /// `<http://example.org/knows>`) instead of `IRI::as_str()` (the bare IRI), producing a
    /// broken hyperlink in the rendered diagram.
    #[test]
    fn reified_predicate_box_href_has_no_angle_brackets() {
        let rdf = OxigraphInMemory::from_str(REIFIED_GRAPH, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
        let graph = VisualRDFGraph::from_rdf(&rdf, separate()).unwrap();
        let diagram = graph.to_diagram().unwrap();

        let predicate_box = diagram
            .boxes()
            .find(|b| b.href() == Some("http://example.org/knows"))
            .expect("the reified :knows predicate should be visualized with a plain, unbracketed href");
        assert!(!predicate_box.title().contains('<'));
    }

    fn diagram_of(turtle: &str, config: RDFVisualizationConfig) -> Diagram {
        let rdf = OxigraphInMemory::from_str(turtle, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
        VisualRDFGraph::from_rdf(&rdf, config).unwrap().to_diagram().unwrap()
    }

    fn embedding() -> RDFVisualizationConfig {
        RDFVisualizationConfig::default()
            .with_embed_triple_terms(true)
            .with_attach_reifiers(false)
    }

    fn separate() -> RDFVisualizationConfig {
        RDFVisualizationConfig::default().with_embed_triple_terms(false)
    }

    fn top_level_titles(diagram: &Diagram) -> HashSet<String> {
        let nesting = diagram.nesting();
        diagram
            .top_level_boxes(&nesting)
            .filter(|b| b.triple_parts().is_none())
            .map(|b| b.title().to_owned())
            .collect()
    }

    fn triple_boxes(diagram: &Diagram) -> Vec<&rudof_viz::DiagramBox> {
        diagram
            .boxes()
            .filter(|b| b.shape() == rudof_viz::Shape::Triple)
            .collect()
    }

    fn title_of(diagram: &Diagram, id: BoxId) -> String {
        diagram.get_box(id).unwrap().title().to_owned()
    }

    #[test]
    fn a_triple_term_that_is_not_embedded_has_an_arrow_to_each_part() {
        let diagram = diagram_of(REIFIED_GRAPH, separate());
        assert!(triple_boxes(&diagram).is_empty());
        let roles: HashSet<_> = diagram.connectors().filter_map(|c| c.label()).collect();
        assert!(roles.is_superset(&HashSet::from(["subj", "pred", "obj"])), "{roles:?}");
    }

    #[test]
    fn an_embedded_non_asserted_triple_term_is_a_triple_box() {
        let diagram = diagram_of(REIFIED_GRAPH, embedding());
        let triples = triple_boxes(&diagram);
        assert_eq!(triples.len(), 1);
        let triple = triples[0];
        assert_eq!(triple.stereotype(), Some("non_asserted_triple_term"));
        let parts = triple.triple_parts().unwrap();
        assert_eq!(parts.outline(), rudof_viz::TripleOutline::Rectangle);
        assert_eq!(parts.predicate(), ":knows");
        assert_eq!(parts.predicate_href(), Some("http://example.org/knows"));
        assert_eq!(title_of(&diagram, parts.subject()), ":alice");
        assert_eq!(title_of(&diagram, parts.object()), ":bob");

        // :alice, :bob and :knows are only drawn inside the triple box.
        let nesting = diagram.nesting();
        let literals = diagram
            .top_level_boxes(&nesting)
            .filter(|b| b.stereotype() == Some("literal"))
            .count();
        assert_eq!(literals, 1);
        let titles = top_level_titles(&diagram);
        assert!(titles.contains(":belief1"), "{titles:?}");
        assert_eq!(titles.len(), 2, "{titles:?}");
        let labels: Vec<_> = diagram.connectors().filter_map(|c| c.label()).collect();
        assert!(!labels.contains(&"subj"), "{labels:?}");
        let reifies = diagram
            .connectors()
            .find(|c| c.target() == triple.id())
            .expect("the reifier points to the triple box");
        assert_eq!(title_of(&diagram, reifies.source()), ":belief1");
    }

    /// The first example of the issue: the triple box holds the same :timbl and :CERN boxes as
    /// the rest of the graph, and the asserted triple is the arrow inside the box.
    const TIMBL: &str = r#"
        prefix : <http://example.org/>
        prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
        prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#>
        :timbl rdfs:label "Tim Berners Lee" ;
               :employer :CERN .
        :r1 rdf:reifies <<( :timbl :employer :CERN )>> ; :start "1984" ; :end "1994" .
        :r2 rdf:reifies <<( :timbl :employer :CERN )>> ; :start "1980" ; :end "1980" .
    "#;

    fn box_with_title<'a>(diagram: &'a Diagram, title: &str) -> &'a rudof_viz::DiagramBox {
        let mut boxes = diagram.boxes().filter(|b| b.title().contains(title));
        let found = boxes.next().unwrap_or_else(|| panic!("no box {title}"));
        assert!(boxes.next().is_none(), "two boxes {title}");
        found
    }

    #[test]
    fn an_embedded_asserted_triple_term_shares_its_subject_and_object() {
        let diagram = diagram_of(TIMBL, embedding());
        let triples = triple_boxes(&diagram);
        assert_eq!(triples.len(), 1, "both reifiers point to the same triple box");
        let triple = triples[0];
        assert_eq!(triple.stereotype(), Some("asserted_triple_term"));
        let parts = triple.triple_parts().unwrap();
        assert_eq!(parts.outline(), rudof_viz::TripleOutline::Rectangle);
        let timbl = box_with_title(&diagram, ":timbl").id();
        assert_eq!(parts.subject(), timbl);
        assert_eq!(parts.object(), box_with_title(&diagram, ":CERN").id());
        // The label still leaves the :timbl inside the box.
        assert!(
            diagram
                .connectors()
                .any(|c| c.source() == timbl && c.label().is_some_and(|l| l.contains("label")))
        );
        // The asserted :employer triple is the arrow of the box, not a second connector.
        assert!(
            !diagram
                .connectors()
                .any(|c| c.label().is_some_and(|l| l.contains(":employer"))),
        );
        let reifiers = diagram.connectors().filter(|c| c.target() == triple.id()).count();
        assert_eq!(reifiers, 2);
    }

    #[test]
    fn a_node_in_two_triple_terms_is_one_box_in_both() {
        let turtle = r#"
            prefix : <http://example.org/>
            prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
            :timbl :employer :CERN ; :award :PA .
            :r1 rdf:reifies <<( :timbl :employer :CERN )>> .
            :r2 rdf:reifies <<( :timbl :award :PA )>> .
        "#;
        let diagram = diagram_of(turtle, embedding());
        let triples = triple_boxes(&diagram);
        assert_eq!(triples.len(), 2);
        let timbl = box_with_title(&diagram, ":timbl").id();
        for t in &triples {
            assert_eq!(t.triple_parts().unwrap().subject(), timbl);
        }
        // One box holds :timbl. A backend that can only nest boxes draws the other one flat.
        let nesting = diagram.nesting();
        let holder = nesting.parent(timbl).expect(":timbl is inside a box");
        assert!(triples.iter().any(|t| t.id() == holder));
        assert_eq!(triples.iter().filter(|t| nesting.is_flat(t.id())).count(), 1);
        // Both asserted triples are drawn by their triple boxes, not by connectors.
        assert!(!diagram.connectors().any(|c| {
            c.label()
                .is_some_and(|l| l.contains(":award") || l.contains(":employer"))
        }));
    }

    #[test]
    fn asserted_triple_terms_hold_the_shared_nodes_first() {
        let turtle = r#"
            prefix : <http://example.org/>
            prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#>
            :timbl rdfs:label "Tim Berners Lee" ;
                   :employer :CERN {| :start "1984" |} .
            << :timbl :worksWith :vint >> :since "1990" .
            << :timbl :knows :tom >> :since "1991" .
        "#;
        // The order of the triples can change from one load to the next.
        for _ in 0..10 {
            let diagram = diagram_of(turtle, embedding());
            let asserted = triple_boxes(&diagram)
                .into_iter()
                .find(|b| b.stereotype() == Some("asserted_triple_term"))
                .unwrap();
            let timbl = box_with_title(&diagram, ":timbl").id();
            assert_eq!(diagram.nesting().parent(timbl), Some(asserted.id()));
            assert!(
                !diagram
                    .connectors()
                    .any(|c| c.label().is_some_and(|l| l.contains(":employer")))
            );
        }
    }

    #[test]
    fn a_triple_term_whose_predicate_has_outgoing_triples_is_not_embedded() {
        let turtle = format!("{REIFIED_GRAPH}\n:knows :since 1990 .");
        let diagram = diagram_of(&turtle, embedding());
        assert!(triple_boxes(&diagram).is_empty());
        let roles: HashSet<_> = diagram.connectors().filter_map(|c| c.label()).collect();
        assert!(roles.is_superset(&HashSet::from(["subj", "pred", "obj"])), "{roles:?}");
    }

    #[test]
    fn nested_triple_terms_are_nested_triple_boxes() {
        let turtle = r#"
            prefix : <http://example.org/>
            prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
            :claim rdf:reifies <<( :alice :says <<( :bob :age 23 )>> )>> .
        "#;
        let diagram = diagram_of(turtle, embedding());
        let triples = triple_boxes(&diagram);
        assert_eq!(triples.len(), 2);
        let outer = triples
            .iter()
            .find(|b| b.triple_parts().unwrap().predicate() == ":says")
            .unwrap();
        let inner_id = outer.triple_parts().unwrap().object();
        let inner = diagram.get_box(inner_id).unwrap().triple_parts().unwrap();
        assert_eq!(inner.predicate(), ":age");
        assert_eq!(title_of(&diagram, inner.subject()), ":bob");
        assert_eq!(diagram.nesting().parent(inner_id), Some(outer.id()));
        assert_eq!(top_level_titles(&diagram), HashSet::from([":claim".to_owned()]));
    }

    #[test]
    fn the_outline_and_the_line_style_of_triple_boxes_are_configurable() {
        let config: RDFVisualizationConfig = toml::from_str(
            r#"
            embed_triple_terms = true
            non_asserted_triple_term_outline = "cloud"
            [non_asserted_triple_term_style]
            line_style = "dotted"
            "#,
        )
        .unwrap();
        let diagram = diagram_of(REIFIED_GRAPH, config);
        let triple = triple_boxes(&diagram)[0];
        assert_eq!(
            triple.triple_parts().unwrap().outline(),
            rudof_viz::TripleOutline::Cloud
        );
        let rule = diagram
            .style_sheet()
            .rules()
            .find(|r| r.name() == "non_asserted_triple_term")
            .unwrap();
        assert_eq!(rule.line_style(), Some(rudof_viz::LineStyle::Dotted));
    }

    #[test]
    fn non_asserted_triple_terms_have_a_dashed_outline_by_default() {
        let diagram = diagram_of(REIFIED_GRAPH, RDFVisualizationConfig::default());
        let rule = |name: &str| {
            diagram
                .style_sheet()
                .rules()
                .find(|r| r.name() == name)
                .and_then(|r| r.line_style())
        };
        assert_eq!(rule("non_asserted"), Some(rudof_viz::LineStyle::Dashed));
        assert_eq!(rule("asserted"), Some(rudof_viz::LineStyle::Normal));
        assert_eq!(rule("non_asserted_triple_term"), Some(rudof_viz::LineStyle::Dashed));
        assert_eq!(rule("asserted_triple_term"), Some(rudof_viz::LineStyle::Normal));
    }

    #[test]
    fn as_plantuml_draws_an_embedded_triple_term_as_a_container() {
        let rdf = OxigraphInMemory::from_str(REIFIED_GRAPH, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap();
        let graph = VisualRDFGraph::from_rdf(&rdf, embedding()).unwrap();
        let mut out = Vec::new();
        graph
            .as_plantuml(&mut out, &DiagramScope::all(), &rudof_viz::VizConfig::default())
            .unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(
            text.contains("rectangle \" \" <<non_asserted_triple_term>> as"),
            "{text}"
        );
        assert!(text.contains("LineStyle 5-5"), "{text}");
        assert!(text.contains(" -> "), "{text}");
    }

    fn merging(embed: bool) -> RDFVisualizationConfig {
        RDFVisualizationConfig::default()
            .with_embed_triple_terms(embed)
            .with_merge_reifiers(true)
    }

    fn titles(diagram: &Diagram) -> HashSet<String> {
        diagram.boxes().map(|b| b.title().to_owned()).collect()
    }

    fn connector_labelled<'a>(diagram: &'a Diagram, label: &str) -> &'a rudof_viz::Connector {
        diagram
            .connectors()
            .find(|c| c.label().is_some_and(|l| l.contains(label)))
            .unwrap_or_else(|| panic!("no connector {label}"))
    }

    #[test]
    fn reifiers_are_not_merged_by_default() {
        let diagram = diagram_of(REIFIED_GRAPH, embedding());
        assert!(titles(&diagram).contains(":belief1"));
    }

    #[test]
    fn a_merged_reifier_is_drawn_as_its_triple_box() {
        let diagram = diagram_of(REIFIED_GRAPH, merging(true));
        assert!(!titles(&diagram).contains(":belief1"), "{:?}", titles(&diagram));
        let triple = triple_boxes(&diagram)[0].id();
        assert_eq!(connector_labelled(&diagram, ":since").source(), triple);
        // The rdf:reifies arrow goes with the reifier.
        assert!(!diagram.connectors().any(|c| c.target() == triple));
    }

    #[test]
    fn the_incoming_triples_of_a_merged_reifier_point_to_its_triple_box() {
        let turtle = format!("{REIFIED_GRAPH}\n:doc :mentions :belief1 .");
        let diagram = diagram_of(&turtle, merging(true));
        let triple = triple_boxes(&diagram)[0].id();
        assert_eq!(connector_labelled(&diagram, ":mentions").target(), triple);
    }

    #[test]
    fn a_reifier_is_merged_into_a_triple_term_that_is_not_embedded() {
        let diagram = diagram_of(REIFIED_GRAPH, merging(false));
        assert!(!titles(&diagram).contains(":belief1"));
        let source = connector_labelled(&diagram, ":since").source();
        let triple_term = diagram.get_box(source).unwrap();
        assert_eq!(triple_term.stereotype(), Some("non_asserted"));
        // The triple term keeps its arrows to its subject, predicate and object.
        assert!(
            diagram
                .connectors()
                .any(|c| c.source() == source && c.label() == Some("subj"))
        );
    }

    #[test]
    fn a_reifier_with_no_other_triples_is_not_merged() {
        let turtle = r#"
            prefix : <http://example.org/>
            prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
            :belief1 rdf:reifies <<( :alice :knows :bob )>> .
        "#;
        let diagram = diagram_of(turtle, merging(true));
        assert!(titles(&diagram).contains(":belief1"));
    }

    #[test]
    fn the_reifiers_of_a_triple_term_with_two_reifiers_are_not_merged() {
        let diagram = diagram_of(TIMBL, merging(true));
        let titles = titles(&diagram);
        assert!(titles.contains(":r1") && titles.contains(":r2"), "{titles:?}");
    }

    #[test]
    fn a_reifier_of_two_triple_terms_is_not_merged() {
        let turtle = r#"
            prefix : <http://example.org/>
            prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
            :r rdf:reifies <<( :alice :knows :bob )>>, <<( :bob :knows :alice )>> ; :since 2020 .
        "#;
        let diagram = diagram_of(turtle, merging(true));
        assert!(titles(&diagram).contains(":r"));
    }

    #[test]
    fn a_reifier_inside_a_triple_term_is_not_merged() {
        let turtle = r#"
            prefix : <http://example.org/>
            prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
            :r rdf:reifies <<( :alice :knows :bob )>> ; :since 2020 .
            :s rdf:reifies <<( :carol :doubts :r )>> .
        "#;
        let diagram = diagram_of(turtle, merging(true));
        assert!(titles(&diagram).contains(":r"));
    }

    #[test]
    fn merge_reifiers_is_read_from_the_configuration() {
        let config: RDFVisualizationConfig = toml::from_str("merge_reifiers = true").unwrap();
        assert!(config.merge_reifiers());
    }

    /// The titles of the literals of `turtle`
    fn literals(turtle: &str, config: RDFVisualizationConfig) -> HashSet<String> {
        let diagram = diagram_of(&format!("prefix : <http://example.org/> {turtle}"), config);
        let literals = diagram.boxes().filter(|b| b.stereotype() == Some("literal"));
        literals.map(|b| b.title().to_owned()).collect()
    }

    #[test]
    fn literals_are_short_by_default() {
        let from_toml: RDFVisualizationConfig = toml::from_str("").unwrap();
        for config in [RDFVisualizationConfig::default(), from_toml] {
            assert_eq!(literals(":a :p 1984 .", config), HashSet::from(["1984".to_owned()]));
        }
    }

    #[test]
    fn literals_that_are_not_short_have_their_datatype() {
        let config = RDFVisualizationConfig::default().with_short_literals(false);
        let titles = literals(":a :p 1984 .", config);
        assert_eq!(titles, HashSet::from(["\"1984\"^^xsd:integer".to_owned()]));
    }

    #[test]
    fn short_literals_are_the_literals_that_turtle_writes_without_a_datatype() {
        let turtle = r#"
            :a :p 1984, -5, 1.50, 2e3, true, "1984", "chat"@fr, "1"^^<http://www.w3.org/2001/XMLSchema#byte> .
        "#;
        let expected = [
            "1984",
            "-5",
            "1.50",
            "2e3",
            "true",
            "\"1984\"",
            "\"chat\"@fr",
            "\"1\"^^xsd:byte",
        ];
        let config = RDFVisualizationConfig::default().with_short_literals(true);
        assert_eq!(literals(turtle, config), expected.map(str::to_owned).into());
    }

    /// Without the datatype, Turtle reads these literals as another term
    #[test]
    fn a_literal_keeps_its_datatype_if_the_short_form_is_another_literal() {
        let turtle = r#"
            prefix xsd: <http://www.w3.org/2001/XMLSchema#>
            :a :p "1984"^^xsd:decimal, "1.5"^^xsd:double, "INF"^^xsd:double, "1"^^xsd:boolean, "5."^^xsd:decimal .
        "#;
        let config = RDFVisualizationConfig::default().with_short_literals(true);
        let titles = literals(turtle, config);
        assert_eq!(titles.len(), 5);
        assert!(titles.iter().all(|title| title.contains("^^xsd:")), "{titles:?}");
    }

    #[test]
    fn short_literals_is_read_from_the_configuration() {
        let config: RDFVisualizationConfig = toml::from_str("short_literals = false").unwrap();
        assert!(!config.short_literals());
    }

    fn attaching() -> RDFVisualizationConfig {
        embedding().with_attach_reifiers(true)
    }

    /// The host of each box with the stereotype of the reifiers, by the title of the reifier
    fn attached(diagram: &Diagram) -> Vec<(&str, BoxId)> {
        let mut attached: Vec<_> = diagram
            .boxes()
            .filter_map(|b| Some((b.title(), diagram.host(b.id())?)))
            .collect();
        attached.sort_unstable_by_key(|(title, _)| *title);
        attached
    }

    #[test]
    fn attached_reifiers_are_on_the_border_of_their_triple_box() {
        let diagram = diagram_of(TIMBL, attaching());
        let triple = triple_boxes(&diagram)[0].id();
        assert_eq!(attached(&diagram), [(":r1", triple), (":r2", triple)]);
        let r1 = box_with_title(&diagram, ":r1");
        assert_eq!(r1.shape(), Shape::Hexagon);
        assert_eq!(r1.stereotype(), Some("reifier"));
        assert_eq!(r1.href(), Some("http://example.org/r1"));
        // Their place shows what they reify
        assert!(
            !diagram
                .connectors()
                .any(|c| c.label().is_some_and(|l| l.contains("reifies")))
        );
        assert_eq!(diagram.connectors().filter(|c| c.source() == r1.id()).count(), 2);
    }

    #[test]
    fn the_annotations_of_a_triple_are_attached_reifiers() {
        let turtle = r#"
            prefix : <http://example.org/>
            :timbl :employer :CERN {| :start 1984 ; :end 1994 |} {| :start 1980 ; :end 1980 |} .
        "#;
        let diagram = diagram_of(turtle, attaching());
        let triple = triple_boxes(&diagram)[0].id();
        assert_eq!(attached(&diagram), [(" ", triple), (" ", triple)]);
        assert_eq!(diagram.connectors().count(), 4);
    }

    #[test]
    fn a_reifier_with_no_other_triples_is_attached() {
        let turtle = r#"
            prefix : <http://example.org/>
            prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
            :r rdf:reifies <<( :alice :knows :bob )>> .
        "#;
        let diagram = diagram_of(turtle, attaching());
        assert_eq!(attached(&diagram).len(), 1);
        assert_eq!(triple_boxes(&diagram).len(), 1);
        assert_eq!(diagram.connectors().count(), 0);
    }

    #[test]
    fn attached_reifiers_are_not_merged() {
        let diagram = diagram_of(REIFIED_GRAPH, attaching().with_merge_reifiers(true));
        assert_eq!(attached(&diagram).len(), 1);
        let source = connector_labelled(&diagram, ":since").source();
        assert_eq!(title_of(&diagram, source), ":belief1");
    }

    /// A box has one place, so it cannot be on two borders, or on a border and inside a box
    #[test]
    fn a_reifier_that_needs_another_place_is_not_attached() {
        let two = ":r rdf:reifies <<( :alice :knows :bob )>>, <<( :bob :knows :alice )>> ; :since 2020 .";
        let inside = ":r rdf:reifies <<( :alice :knows :bob )>> . << :carol :doubts :r >> :since 2020 .";
        let own_box = ":r rdf:reifies <<( :alice :knows :bob )>> . :knows :since 1990 .";
        for turtle in [two, inside, own_box] {
            let prefixes = "prefix : <http://example.org/> prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>";
            let diagram = diagram_of(&format!("{prefixes} {turtle}"), attaching());
            assert!(!attached(&diagram).iter().any(|(title, _)| *title == ":r"), "{turtle}");
            assert!(titles(&diagram).contains(":r"), "{turtle}");
            assert!(
                diagram
                    .connectors()
                    .any(|c| c.label().is_some_and(|l| l.contains("reifies")))
            );
        }
    }

    #[test]
    fn the_shape_and_the_colors_of_the_attached_reifiers_are_configurable() {
        let config: RDFVisualizationConfig = toml::from_str(
            r##"
            embed_triple_terms = true
            attach_reifiers = true
            reifier_shape = "ellipse"
            [reifier_style]
            background_color = "#E97132"
            "##,
        )
        .unwrap();
        let diagram = diagram_of(REIFIED_GRAPH, config);
        assert_eq!(box_with_title(&diagram, ":belief1").shape(), Shape::Ellipse);
        let rule = diagram.style_sheet().rules().find(|r| r.name() == "reifier").unwrap();
        assert_eq!(rule.background_color(), Some(rudof_viz::Color::Rgb(0xE9, 0x71, 0x32)));
    }

    #[test]
    fn by_default_triple_terms_are_boxes_with_their_reifiers_on_the_border() {
        let from_toml: RDFVisualizationConfig = toml::from_str("").unwrap();
        for config in [RDFVisualizationConfig::default(), from_toml] {
            let diagram = diagram_of(TIMBL, config);
            assert_eq!(triple_boxes(&diagram).len(), 1);
            assert_eq!(attached(&diagram).len(), 2);
        }
    }

    /// The configurations that already merge the reifiers give the same diagrams as before
    #[test]
    fn merge_reifiers_turns_off_the_default_of_attach_reifiers() {
        let config = |text: &str| toml::from_str::<RDFVisualizationConfig>(text).unwrap();
        assert!(!config("merge_reifiers = true").attach_reifiers());
        assert!(config("merge_reifiers = true\nattach_reifiers = true").attach_reifiers());
        assert!(!config("attach_reifiers = false").attach_reifiers());

        let diagram = diagram_of(REIFIED_GRAPH, config("merge_reifiers = true"));
        assert!(attached(&diagram).is_empty());
        assert!(!titles(&diagram).contains(":belief1"));
    }

    #[test]
    fn the_defaults_are_the_same_after_a_round_trip() {
        let config = RDFVisualizationConfig::default();
        let text = toml::to_string(&config).unwrap();
        let read: RDFVisualizationConfig = toml::from_str(&text).unwrap();
        assert_eq!(read.attach_reifiers(), config.attach_reifiers());
        assert_eq!(read.embed_triple_terms(), config.embed_triple_terms());
    }
    const SCHEMA: &str = r#"
        prefix : <http://example.org/>
        prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
        prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#>

        :timbl :name "Tim Berners-Lee" ;
               :employer :CERN .
        :employer rdfs:domain :Person ;
                  rdfs:range  :Company .
        rdfs:domain a rdf:Property .
        rdfs:range a rdf:Property .
    "#;

    fn with_predicates(nodes: PredicateNodes) -> RDFVisualizationConfig {
        RDFVisualizationConfig::default().with_predicate_nodes(nodes)
    }

    /// The connectors as `source -- target` for a line, and `source -label-> target` for an arrow
    fn arrows(diagram: &Diagram) -> Vec<String> {
        let mut arrows: Vec<_> = diagram
            .connectors()
            .map(|c| {
                let (source, target) = (title_of(diagram, c.source()), title_of(diagram, c.target()));
                let label = c.label().map(|l| l.trim_end_matches("]]").rsplit(' ').next().unwrap());
                match c.kind() {
                    ConnectorKind::Line => format!("{source} -- {target}"),
                    _ => format!("{source} -{}-> {target}", label.unwrap_or_default()),
                }
            })
            .collect();
        arrows.sort_unstable();
        arrows
    }

    /// The boxes without a border, which are the predicates
    fn predicate_boxes(diagram: &Diagram) -> Vec<&str> {
        let mut titles: Vec<_> = diagram
            .boxes()
            .filter(|b| b.shape() == Shape::Text)
            .map(|b| b.title())
            .collect();
        titles.sort_unstable();
        titles
    }

    #[test]
    fn by_default_predicates_are_labels() {
        let diagram = diagram_of(SCHEMA, RDFVisualizationConfig::default());
        assert!(predicate_boxes(&diagram).is_empty());
        assert!(arrows(&diagram).contains(&":timbl -:employer-> :CERN".to_owned()));
    }

    #[test]
    fn all_the_predicates_are_nodes() {
        let diagram = diagram_of(SCHEMA, with_predicates(PredicateNodes::All));
        assert_eq!(
            predicate_boxes(&diagram),
            [":employer", ":name", "rdf:type", "rdfs:domain", "rdfs:range"]
        );
        assert_eq!(
            arrows(&diagram),
            [
                ":employer -- rdfs:domain",
                ":employer -- rdfs:range",
                ":employer --> :CERN",
                ":name --> \"Tim Berners-Lee\"",
                ":timbl -- :employer",
                ":timbl -- :name",
                "rdf:type --> rdf:Property",
                "rdfs:domain -- rdf:type",
                "rdfs:domain --> :Person",
                "rdfs:range -- rdf:type",
                "rdfs:range --> :Company",
            ]
        );
        // Each IRI is drawn once
        assert_eq!(diagram.boxes().count(), titles(&diagram).len());
        let employer = box_with_title(&diagram, ":employer");
        assert_eq!(employer.href(), Some("http://example.org/employer"));
    }

    #[test]
    fn only_the_predicates_with_their_own_triples_are_nodes() {
        let diagram = diagram_of(SCHEMA, with_predicates(PredicateNodes::Described));
        assert_eq!(predicate_boxes(&diagram), [":employer", "rdfs:domain", "rdfs:range"]);
        assert_eq!(
            arrows(&diagram),
            [
                ":employer -- rdfs:domain",
                ":employer -- rdfs:range",
                ":employer --> :CERN",
                ":timbl -- :employer",
                ":timbl -:name-> \"Tim Berners-Lee\"",
                "rdfs:domain --> :Person",
                "rdfs:domain -rdf:type-> rdf:Property",
                "rdfs:range --> :Company",
                "rdfs:range -rdf:type-> rdf:Property",
            ]
        );
    }

    #[test]
    fn a_predicate_that_is_an_object_is_a_node() {
        let turtle = "prefix : <http://example.org/> :a :p :b . :form :field :p .";
        let diagram = diagram_of(turtle, with_predicates(PredicateNodes::Described));
        assert_eq!(predicate_boxes(&diagram), [":p"]);
        assert_eq!(arrows(&diagram), [":a -- :p", ":form -:field-> :p", ":p --> :b"]);
    }

    /// A node for the predicate inside a box would show a second triple
    #[test]
    fn a_triple_term_keeps_its_predicate_inside_its_box() {
        let diagram = diagram_of(TIMBL, with_predicates(PredicateNodes::All));
        let triple = triple_boxes(&diagram)[0];
        assert!(triple.triple_parts().unwrap().predicate().contains("employer"));
        assert!(!predicate_boxes(&diagram).contains(&":employer"));
        assert_eq!(attached(&diagram).len(), 2);
        assert!(predicate_boxes(&diagram).contains(&":start"));
    }

    #[test]
    fn a_triple_term_shares_the_node_of_a_described_predicate() {
        let turtle = r#"
            prefix : <http://example.org/>
            :timbl :employer :CERN {| :start 1984 |} .
            :form :field :employer .
        "#;
        for config in [
            with_predicates(PredicateNodes::Described),
            with_predicates(PredicateNodes::Described).with_embed_triple_terms(false),
            with_predicates(PredicateNodes::All).with_embed_triple_terms(false),
        ] {
            let diagram = diagram_of(turtle, config);
            assert!(triple_boxes(&diagram).is_empty());
            let employers = diagram.boxes().filter(|b| b.title() == ":employer");
            assert_eq!(employers.map(|b| b.shape()).collect::<Vec<_>>(), [Shape::Text]);
            let arrows = arrows(&diagram);
            for arrow in ["  -pred-> :employer", ":timbl -- :employer", ":employer --> :CERN"] {
                assert!(arrows.contains(&arrow.to_owned()), "{arrow}: {arrows:?}");
            }
        }
    }

    #[test]
    fn predicate_nodes_is_read_from_the_configuration() {
        for (text, expected) in [
            ("", PredicateNodes::None),
            ("predicate_nodes = \"none\"", PredicateNodes::None),
            ("predicate_nodes = \"all\"", PredicateNodes::All),
            ("predicate_nodes = \"described\"", PredicateNodes::Described),
        ] {
            let config: RDFVisualizationConfig = toml::from_str(text).unwrap();
            assert_eq!(config.predicate_nodes(), expected);
        }
    }

    const DATASET: &str = r#"
        prefix : <http://example.org/>
        :g1 :creator :alice .
        :g1 { :alice :knows _:x . :g2 :topic :bob }
        :g2 { :alice :age 23 . _:x :name "X" }
    "#;

    fn dataset_diagram(trig: &str) -> Diagram {
        let rdf = OxigraphInMemory::from_str(trig, &RDFFormat::TriG, None, &ReaderMode::Strict).unwrap();
        let mut graph = VisualRDFGraph::from_rdf(&rdf, RDFVisualizationConfig::default()).unwrap();
        for name in rdf.graph_names() {
            graph.add_named_graph(name, &rdf.named_graph(name).unwrap()).unwrap();
        }
        graph.to_diagram().unwrap()
    }

    /// The titles of the boxes inside the figure of the graph `name`, in order.
    fn titles_inside<'a>(diagram: &'a Diagram, name: &str) -> Vec<&'a str> {
        let figure = figure(diagram, name);
        let held = diagram.held_boxes(&diagram.nesting(), figure.id());
        let mut titles: Vec<_> = held.iter().map(|b| b.title()).collect();
        titles.sort_unstable();
        titles
    }

    fn figure<'a>(diagram: &'a Diagram, name: &str) -> &'a DiagramBox {
        let mut figures = diagram.boxes().filter(|b| b.shape() == Shape::Group);
        figures.find(|b| b.title() == name).unwrap()
    }

    fn name_box<'a>(diagram: &'a Diagram, name: &str) -> &'a DiagramBox {
        let mut attached = diagram.attached_boxes(figure(diagram, name).id());
        attached.find(|b| b.stereotype() == Some("graph_name")).unwrap()
    }

    #[test]
    fn a_named_graph_is_a_figure_around_its_triples() {
        let diagram = dataset_diagram(DATASET);
        assert_eq!(titles_inside(&diagram, ":g1"), [":alice", ":bob", ":g2", "_:b1"]);
        assert_eq!(titles_inside(&diagram, ":g2"), ["\"X\"", "23", ":alice", "_:b1"]);
        assert_eq!(
            arrows(&diagram),
            [
                ":alice -:age-> 23",
                ":alice -:knows-> _:b1",
                ":g1 -:creator-> :alice",
                ":g2 -- :g2",
                ":g2 -:topic-> :bob",
                "_:b1 -:name-> \"X\"",
            ]
        );
    }

    #[test]
    fn the_name_of_a_graph_is_on_its_border_with_the_annotations() {
        let diagram = dataset_diagram(DATASET);
        let name = name_box(&diagram, ":g1");
        assert_eq!(name.href(), Some("http://example.org/g1"));
        let annotation = diagram.connectors().find(|c| c.source() == name.id()).unwrap();
        // The `:alice` of the default graph is outside the figures
        let alice = annotation.target();
        assert_eq!(diagram.get_box(alice).unwrap().title(), ":alice");
        assert_eq!(diagram.nesting().parent(alice), None);
    }

    /// The name of a graph can be a node of another graph. A dotted line joins the two boxes.
    #[test]
    fn a_dotted_line_joins_a_graph_name_inside_another_graph() {
        let diagram = dataset_diagram(DATASET);
        let name = name_box(&diagram, ":g2");
        let line = diagram.connectors().find(|c| c.target() == name.id()).unwrap();
        assert_eq!(line.kind(), ConnectorKind::Line);
        let parent = diagram.nesting().parent(line.source());
        assert_eq!(parent, Some(figure(&diagram, ":g1").id()));
    }

    #[test]
    fn a_graph_name_inside_a_triple_term_has_two_boxes() {
        let diagram = dataset_diagram(
            "prefix : <http://example.org/> \
             prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> \
             :r rdf:reifies <<( :g :creator :alice )>> . :g { :a :p :b }",
        );
        let name = name_box(&diagram, ":g");
        let line = diagram.connectors().find(|c| c.target() == name.id()).unwrap();
        let triple = diagram.nesting().parent(line.source()).unwrap();
        assert_eq!(diagram.get_box(triple).unwrap().shape(), Shape::Triple);
    }

    #[test]
    fn a_named_graph_can_have_triple_terms_and_a_blank_node_as_name() {
        let diagram = dataset_diagram(
            "prefix : <http://example.org/> \
             _:g :date 2024 . _:g { :a :p :b {| :since 2020 |} }",
        );
        let figure = diagram.boxes().find(|b| b.shape() == Shape::Group).unwrap();
        let name = diagram.attached_boxes(figure.id()).next().unwrap();
        assert_eq!(name.title(), " ");
        let date = diagram.connectors().find(|c| c.source() == name.id()).unwrap();
        assert_eq!(diagram.get_box(date.target()).unwrap().title(), "2024");
        let held = diagram.held_boxes(&diagram.nesting(), figure.id());
        let triple = held.iter().find(|b| b.shape() == Shape::Triple).unwrap();
        assert_eq!(diagram.attached_boxes(triple.id()).count(), 1);
    }

    #[test]
    fn the_style_of_the_named_graphs_can_change() {
        let config: RDFVisualizationConfig = toml::from_str(
            r##"
            named_graph_outline = "cloud"
            graph_name_shape = "hexagon"
            named_graph_style = { line_color = "red", background_color = "#ffffff" }
            "##,
        )
        .unwrap();
        let rdf = OxigraphInMemory::from_str(DATASET, &RDFFormat::TriG, None, &ReaderMode::Strict).unwrap();
        let mut graph = VisualRDFGraph::from_rdf(&rdf, config).unwrap();
        let name = rdf.graph_names()[0];
        graph.add_named_graph(name, &rdf.named_graph(name).unwrap()).unwrap();
        let diagram = graph.to_diagram().unwrap();
        assert_eq!(figure(&diagram, ":g1").outline(), Some(rudof_viz::TripleOutline::Cloud));
        assert_eq!(name_box(&diagram, ":g1").shape(), Shape::Hexagon);
        let rule = diagram
            .style_sheet()
            .rules()
            .find(|r| r.name() == "named_graph")
            .unwrap();
        assert_eq!(rule.line_color(), Some(rudof_viz::Color::Red));
    }
}

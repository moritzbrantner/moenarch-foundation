//! The graph model and the index form the algorithms run on.

use std::collections::{BTreeMap, BTreeSet};

use media_core::Result;

use crate::error::invalid_argument;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Variants describing graph kind.
pub enum GraphKind {
    /// The directed variant.
    Directed,
    /// The undirected variant.
    Undirected,
}

#[derive(Debug, Clone, PartialEq)]
/// Data type for graph edge.
pub struct GraphEdge {
    /// The source value.
    pub source: String,
    /// The target value.
    pub target: String,
    /// The weight value.
    pub weight: f64,
}

impl GraphEdge {
    /// Creates a new value.
    pub fn new(source: impl Into<String>, target: impl Into<String>) -> Result<Self> {
        Self::weighted(source, target, 1.0)
    }

    /// Returns weighted.
    pub fn weighted(
        source: impl Into<String>,
        target: impl Into<String>,
        weight: f64,
    ) -> Result<Self> {
        let edge = Self {
            source: source.into(),
            target: target.into(),
            weight,
        };
        edge.validate()?;
        Ok(edge)
    }

    /// Validates this value.
    pub fn validate(&self) -> Result<()> {
        if self.source.is_empty() {
            return Err(invalid_argument("edge source must not be empty"));
        }
        if self.target.is_empty() {
            return Err(invalid_argument("edge target must not be empty"));
        }
        if !self.weight.is_finite() {
            return Err(invalid_argument("edge weight must be finite"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
/// Data type for graph.
pub struct Graph {
    pub(crate) kind: GraphKind,
    nodes: BTreeSet<String>,
    pub(crate) edges: Vec<GraphEdge>,
}

impl Graph {
    /// Creates a new value.
    pub fn new(kind: GraphKind) -> Self {
        Self {
            kind,
            nodes: BTreeSet::new(),
            edges: Vec::new(),
        }
    }

    /// Returns directed.
    pub fn directed() -> Self {
        Self::new(GraphKind::Directed)
    }

    /// Returns undirected.
    pub fn undirected() -> Self {
        Self::new(GraphKind::Undirected)
    }

    /// Builds this value from edges.
    pub fn from_edges(kind: GraphKind, edges: impl IntoIterator<Item = GraphEdge>) -> Result<Self> {
        let mut graph = Self::new(kind);
        for edge in edges {
            graph.add_edge(edge)?;
        }
        Ok(graph)
    }

    /// Returns kind.
    pub fn kind(&self) -> GraphKind {
        self.kind
    }

    /// Adds add node to this value.
    pub fn add_node(&mut self, node_id: impl Into<String>) -> Result<()> {
        let node_id = node_id.into();
        if node_id.is_empty() {
            return Err(invalid_argument("node id must not be empty"));
        }
        self.nodes.insert(node_id);
        Ok(())
    }

    /// Adds add edge to this value.
    pub fn add_edge(&mut self, edge: GraphEdge) -> Result<()> {
        let edge = normalize_edge(self.kind, edge)?;
        self.nodes.insert(edge.source.clone());
        self.nodes.insert(edge.target.clone());
        self.edges.push(edge);
        Ok(())
    }

    /// Returns connect.
    pub fn connect(&mut self, source: impl Into<String>, target: impl Into<String>) -> Result<()> {
        self.add_edge(GraphEdge::new(source, target)?)
    }

    /// Returns connect weighted.
    pub fn connect_weighted(
        &mut self,
        source: impl Into<String>,
        target: impl Into<String>,
        weight: f64,
    ) -> Result<()> {
        self.add_edge(GraphEdge::weighted(source, target, weight)?)
    }

    /// Returns contains node.
    pub fn contains_node(&self, node_id: &str) -> bool {
        self.nodes.contains(node_id)
    }

    /// Returns node count.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Returns edge count.
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Returns whether is empty.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Returns node identifiers.
    pub fn node_ids(&self) -> impl Iterator<Item = &str> {
        self.nodes.iter().map(String::as_str)
    }

    /// Returns edges.
    pub fn edges(&self) -> &[GraphEdge] {
        &self.edges
    }
}

fn normalize_edge(kind: GraphKind, mut edge: GraphEdge) -> Result<GraphEdge> {
    edge.validate()?;
    if kind == GraphKind::Undirected && edge.source > edge.target {
        std::mem::swap(&mut edge.source, &mut edge.target);
    }
    Ok(edge)
}

pub(crate) fn ensure_node_exists(graph: &Graph, node_id: &str) -> Result<()> {
    if graph.contains_node(node_id) {
        return Ok(());
    }
    Err(invalid_argument(format!("unknown node `{node_id}`")))
}

pub(crate) fn node_index(graph: &Graph) -> (Vec<String>, BTreeMap<String, usize>) {
    let nodes = graph.node_ids().map(str::to_string).collect::<Vec<_>>();
    let index_by_node = nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.clone(), index))
        .collect::<BTreeMap<_, _>>();
    (nodes, index_by_node)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TraversalMode {
    Native,
    Undirected,
}

pub(crate) fn build_adjacency(
    graph: &Graph,
    index_by_node: &BTreeMap<String, usize>,
    mode: TraversalMode,
) -> Vec<Vec<(usize, f64)>> {
    let mut adjacency = vec![Vec::new(); index_by_node.len()];
    for edge in &graph.edges {
        let source = index_by_node[edge.source.as_str()];
        let target = index_by_node[edge.target.as_str()];
        adjacency[source].push((target, edge.weight));
        if (graph.kind == GraphKind::Undirected || mode == TraversalMode::Undirected)
            && source != target
        {
            adjacency[target].push((source, edge.weight));
        }
    }
    for neighbors in &mut adjacency {
        neighbors.sort_by(|left, right| {
            left.0
                .cmp(&right.0)
                .then_with(|| left.1.partial_cmp(&right.1).unwrap())
        });
    }
    adjacency
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_undirected_edges() {
        let mut graph = Graph::undirected();
        graph.connect_weighted("z", "a", 2.0).unwrap();

        assert_eq!(graph.edges()[0].source, "a");
        assert_eq!(graph.edges()[0].target, "z");
    }
}

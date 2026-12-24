//! Connected components.

use std::collections::{BTreeMap, BTreeSet};

use graph_kernels::strongly_connected_components as kernel_strong_components;
use media_core::Result;

use crate::error::invalid_argument;
use crate::graph::{build_adjacency, node_index, Graph, GraphKind, TraversalMode};

#[derive(Debug, Clone, PartialEq)]
/// Data type for graph component.
pub struct GraphComponent {
    /// The nodes value.
    pub nodes: Vec<String>,
    /// The edge count value.
    pub edge_count: usize,
    /// The total weight value.
    pub total_weight: f64,
}

/// Returns connected components.
pub fn connected_components(graph: &Graph) -> Result<Vec<GraphComponent>> {
    if graph.kind != GraphKind::Undirected {
        return Err(invalid_argument(
            "connected components require an undirected graph; use weakly_connected_components or strongly_connected_components for directed graphs",
        ));
    }
    Ok(weakly_connected_components(graph))
}

/// Returns weakly connected components.
pub fn weakly_connected_components(graph: &Graph) -> Vec<GraphComponent> {
    let (nodes, index_by_node) = node_index(graph);
    let adjacency = build_adjacency(graph, &index_by_node, TraversalMode::Undirected);
    component_search(graph, &nodes, &index_by_node, &adjacency)
}

/// Returns strongly connected components using the shared graph kernel.
pub fn strongly_connected_components(graph: &Graph) -> Vec<GraphComponent> {
    let (nodes, index_by_node) = node_index(graph);
    let adjacency = build_adjacency(graph, &index_by_node, TraversalMode::Native);
    let mut components = kernel_strong_components(0..nodes.len(), |index| {
        adjacency[*index].iter().map(|(neighbor, _)| *neighbor)
    })
    .into_iter()
    .map(|component| build_component(graph, &nodes, &index_by_node, component))
    .collect::<Vec<_>>();
    components.sort_by(|left, right| left.nodes.cmp(&right.nodes));
    components
}

/// Returns whether is connected.
pub fn is_connected(graph: &Graph) -> Result<bool> {
    Ok(connected_components(graph)?.len() <= 1)
}

/// Returns whether is weakly connected.
pub fn is_weakly_connected(graph: &Graph) -> bool {
    weakly_connected_components(graph).len() <= 1
}

/// Returns whether is strongly connected.
pub fn is_strongly_connected(graph: &Graph) -> bool {
    strongly_connected_components(graph).len() <= 1
}

fn component_search(
    graph: &Graph,
    nodes: &[String],
    index_by_node: &BTreeMap<String, usize>,
    adjacency: &[Vec<(usize, f64)>],
) -> Vec<GraphComponent> {
    let mut visited = vec![false; nodes.len()];
    let mut components = Vec::new();
    for start in 0..nodes.len() {
        if visited[start] {
            continue;
        }
        let mut stack = vec![start];
        let mut component = Vec::new();
        visited[start] = true;
        while let Some(node) = stack.pop() {
            component.push(node);
            for &(neighbor, _) in adjacency[node].iter().rev() {
                if visited[neighbor] {
                    continue;
                }
                visited[neighbor] = true;
                stack.push(neighbor);
            }
        }
        component.sort_unstable();
        components.push(build_component(graph, nodes, index_by_node, component));
    }
    components.sort_by(|left, right| left.nodes.cmp(&right.nodes));
    components
}

fn build_component(
    graph: &Graph,
    nodes: &[String],
    index_by_node: &BTreeMap<String, usize>,
    component: Vec<usize>,
) -> GraphComponent {
    let node_set = component.iter().copied().collect::<BTreeSet<_>>();
    let component_nodes = component
        .iter()
        .map(|index| nodes[*index].clone())
        .collect::<Vec<_>>();
    let mut edge_count = 0;
    let mut total_weight = 0.0;
    for edge in &graph.edges {
        let source = index_by_node[edge.source.as_str()];
        let target = index_by_node[edge.target.as_str()];
        if node_set.contains(&source) && node_set.contains(&target) {
            edge_count += 1;
            total_weight += edge.weight;
        }
    }
    GraphComponent {
        nodes: component_nodes,
        edge_count,
        total_weight,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::GraphEdge;
    use media_core::DetectError;

    #[test]
    fn distinguishes_weak_and_strong_connectivity() {
        let graph = Graph::from_edges(
            GraphKind::Directed,
            [
                GraphEdge::new("a", "b").unwrap(),
                GraphEdge::new("b", "c").unwrap(),
            ],
        )
        .unwrap();

        assert!(is_weakly_connected(&graph));
        assert!(!is_strongly_connected(&graph));
        assert_eq!(strongly_connected_components(&graph).len(), 3);
    }

    #[test]
    fn strong_component_members_preserve_lexicographic_order() {
        let graph = Graph::from_edges(
            GraphKind::Directed,
            [
                GraphEdge::new("b", "a").unwrap(),
                GraphEdge::new("a", "b").unwrap(),
            ],
        )
        .unwrap();

        let components = strongly_connected_components(&graph);
        assert_eq!(components.len(), 1);
        assert_eq!(components[0].nodes, vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn connected_components_require_undirected_graphs() {
        let graph = Graph::from_edges(
            GraphKind::Directed,
            [
                GraphEdge::new("a", "b").unwrap(),
                GraphEdge::new("c", "d").unwrap(),
            ],
        )
        .unwrap();

        let error = connected_components(&graph).unwrap_err();
        assert!(matches!(error, DetectError::InvalidArgument(_)));
    }
}

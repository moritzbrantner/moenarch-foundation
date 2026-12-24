//! Single-source shortest paths.

use std::collections::BTreeMap;

use media_core::Result;

use crate::error::invalid_argument;
use crate::graph::{build_adjacency, ensure_node_exists, node_index, Graph, TraversalMode};

#[derive(Debug, Clone, PartialEq)]
/// Data type for shortest path.
pub struct ShortestPath {
    /// The nodes value.
    pub nodes: Vec<String>,
    /// The total weight value.
    pub total_weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
/// Data type for shortest path tree.
pub struct ShortestPathTree {
    /// The source value.
    pub source: String,
    /// The distances value.
    pub distances: BTreeMap<String, f64>,
    /// The predecessors value.
    pub predecessors: BTreeMap<String, Option<String>>,
}

impl ShortestPathTree {
    /// Returns path to.
    pub fn path_to(&self, target: &str) -> Option<ShortestPath> {
        let total_weight = *self.distances.get(target)?;
        let mut nodes = Vec::new();
        let mut current = target;
        loop {
            nodes.push(current.to_string());
            let parent = self.predecessors.get(current)?;
            match parent {
                Some(parent) => current = parent,
                None => break,
            }
        }
        nodes.reverse();
        Some(ShortestPath {
            nodes,
            total_weight,
        })
    }
}

/// Returns shortest paths from.
pub fn shortest_paths_from(graph: &Graph, source: &str) -> Result<ShortestPathTree> {
    ensure_node_exists(graph, source)?;
    if graph.edges.iter().any(|edge| edge.weight < 0.0) {
        return Err(invalid_argument(
            "shortest path requires non-negative edge weights",
        ));
    }

    let (nodes, index_by_node) = node_index(graph);
    let adjacency = build_adjacency(graph, &index_by_node, TraversalMode::Native);
    let source_index = index_by_node[source];
    let mut distances = vec![f64::INFINITY; nodes.len()];
    let mut predecessors = vec![None; nodes.len()];
    let mut visited = vec![false; nodes.len()];
    distances[source_index] = 0.0;

    loop {
        let next = distances
            .iter()
            .enumerate()
            .filter(|(index, _)| !visited[*index])
            .min_by(|left, right| left.1.partial_cmp(right.1).unwrap());
        let Some((node_index, distance)) = next else {
            break;
        };
        if !distance.is_finite() {
            break;
        }
        visited[node_index] = true;
        for &(neighbor, weight) in &adjacency[node_index] {
            let candidate = distances[node_index] + weight;
            if candidate < distances[neighbor] {
                distances[neighbor] = candidate;
                predecessors[neighbor] = Some(node_index);
            }
        }
    }

    let mut reachable_distances = BTreeMap::new();
    let mut reachable_predecessors = BTreeMap::new();
    for (index, node) in nodes.iter().enumerate() {
        if !distances[index].is_finite() {
            continue;
        }
        reachable_distances.insert(node.clone(), distances[index]);
        reachable_predecessors.insert(
            node.clone(),
            predecessors[index].map(|parent| nodes[parent].clone()),
        );
    }

    Ok(ShortestPathTree {
        source: source.to_string(),
        distances: reachable_distances,
        predecessors: reachable_predecessors,
    })
}

/// Returns shortest path.
pub fn shortest_path(graph: &Graph, source: &str, target: &str) -> Result<Option<ShortestPath>> {
    ensure_node_exists(graph, target)?;
    Ok(shortest_paths_from(graph, source)?.path_to(target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{GraphEdge, GraphKind};
    use media_core::DetectError;

    #[test]
    fn computes_shortest_path() {
        let graph = Graph::from_edges(
            GraphKind::Undirected,
            [
                GraphEdge::weighted("a", "b", 1.0).unwrap(),
                GraphEdge::weighted("b", "c", 2.0).unwrap(),
                GraphEdge::weighted("a", "c", 5.0).unwrap(),
            ],
        )
        .unwrap();

        let path = shortest_path(&graph, "a", "c").unwrap().unwrap();
        assert_eq!(
            path.nodes,
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
        assert_eq!(path.total_weight, 3.0);
    }

    #[test]
    fn rejects_negative_edge_weights_for_shortest_path() {
        let graph = Graph::from_edges(
            GraphKind::Directed,
            [GraphEdge::weighted("a", "b", -1.0).unwrap()],
        )
        .unwrap();

        let error = shortest_paths_from(&graph, "a").unwrap_err();
        assert!(matches!(error, DetectError::InvalidArgument(_)));
    }
}

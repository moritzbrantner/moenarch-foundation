//! Cycle detection and topological order.

use graph_kernels::topological_sort as kernel_topological_sort;
use media_core::Result;

use crate::error::invalid_argument;
use crate::graph::{build_adjacency, node_index, Graph, GraphKind, TraversalMode};

#[derive(Debug, Clone, PartialEq)]
/// Data type for graph cycle.
pub struct GraphCycle {
    /// The nodes value.
    pub nodes: Vec<String>,
}

/// Returns a deterministic topological ordering for a directed acyclic graph.
pub fn topological_order(graph: &Graph) -> Result<Vec<String>> {
    if graph.kind != GraphKind::Directed {
        return Err(invalid_argument(
            "topological ordering requires a directed graph",
        ));
    }
    let (nodes, index_by_node) = node_index(graph);
    let adjacency = build_adjacency(graph, &index_by_node, TraversalMode::Native);
    let order = kernel_topological_sort(0..nodes.len(), |index| {
        adjacency[*index].iter().map(|(neighbor, _)| *neighbor)
    })
    .map_err(|_| invalid_argument("topological ordering requires an acyclic graph"))?;
    Ok(order
        .into_iter()
        .map(|index| nodes[index].clone())
        .collect())
}

/// Returns find cycle.
pub fn find_cycle(graph: &Graph) -> Option<GraphCycle> {
    let (nodes, index_by_node) = node_index(graph);
    let adjacency = build_adjacency(graph, &index_by_node, TraversalMode::Native);
    let cycle = match graph.kind {
        GraphKind::Directed => find_directed_cycle(&adjacency),
        GraphKind::Undirected => find_undirected_cycle(&adjacency),
    }?;
    Some(GraphCycle {
        nodes: cycle
            .into_iter()
            .map(|index| nodes[index].clone())
            .collect(),
    })
}

/// Returns whether has cycle.
pub fn has_cycle(graph: &Graph) -> bool {
    find_cycle(graph).is_some()
}

fn find_directed_cycle(adjacency: &[Vec<(usize, f64)>]) -> Option<Vec<usize>> {
    let mut state = vec![0_u8; adjacency.len()];
    let mut stack = Vec::new();
    let mut positions = vec![None; adjacency.len()];
    for node in 0..adjacency.len() {
        if state[node] == 0 {
            if let Some(cycle) =
                find_directed_cycle_from(node, adjacency, &mut state, &mut stack, &mut positions)
            {
                return Some(cycle);
            }
        }
    }
    None
}

fn find_directed_cycle_from(
    node: usize,
    adjacency: &[Vec<(usize, f64)>],
    state: &mut [u8],
    stack: &mut Vec<usize>,
    positions: &mut [Option<usize>],
) -> Option<Vec<usize>> {
    state[node] = 1;
    positions[node] = Some(stack.len());
    stack.push(node);
    for &(neighbor, _) in &adjacency[node] {
        match state[neighbor] {
            0 => {
                if let Some(cycle) =
                    find_directed_cycle_from(neighbor, adjacency, state, stack, positions)
                {
                    return Some(cycle);
                }
            }
            1 => {
                let start = positions[neighbor].expect("active stack position must exist");
                let mut cycle = stack[start..].to_vec();
                cycle.push(neighbor);
                return Some(cycle);
            }
            _ => {}
        }
    }
    stack.pop();
    positions[node] = None;
    state[node] = 2;
    None
}

fn find_undirected_cycle(adjacency: &[Vec<(usize, f64)>]) -> Option<Vec<usize>> {
    let mut visited = vec![false; adjacency.len()];
    let mut stack = Vec::new();
    let mut positions = vec![None; adjacency.len()];
    for node in 0..adjacency.len() {
        if !visited[node] {
            if let Some(cycle) = find_undirected_cycle_from(
                node,
                None,
                adjacency,
                &mut visited,
                &mut stack,
                &mut positions,
            ) {
                return Some(cycle);
            }
        }
    }
    None
}

fn find_undirected_cycle_from(
    node: usize,
    parent: Option<usize>,
    adjacency: &[Vec<(usize, f64)>],
    visited: &mut [bool],
    stack: &mut Vec<usize>,
    positions: &mut [Option<usize>],
) -> Option<Vec<usize>> {
    visited[node] = true;
    positions[node] = Some(stack.len());
    stack.push(node);
    for &(neighbor, _) in &adjacency[node] {
        if Some(neighbor) == parent {
            continue;
        }
        if !visited[neighbor] {
            if let Some(cycle) = find_undirected_cycle_from(
                neighbor,
                Some(node),
                adjacency,
                visited,
                stack,
                positions,
            ) {
                return Some(cycle);
            }
            continue;
        }
        if let Some(start) = positions[neighbor] {
            let mut cycle = stack[start..].to_vec();
            cycle.push(neighbor);
            return Some(cycle);
        }
    }
    stack.pop();
    positions[node] = None;
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::GraphEdge;

    #[test]
    fn finds_directed_cycle() {
        let graph = Graph::from_edges(
            GraphKind::Directed,
            [
                GraphEdge::new("a", "b").unwrap(),
                GraphEdge::new("b", "c").unwrap(),
                GraphEdge::new("c", "a").unwrap(),
            ],
        )
        .unwrap();

        let cycle = find_cycle(&graph).unwrap();
        assert_eq!(
            cycle.nodes,
            vec![
                "a".to_string(),
                "b".to_string(),
                "c".to_string(),
                "a".to_string()
            ]
        );
    }

    #[test]
    fn topological_order_is_deterministic_and_detects_cycles() {
        let dag = Graph::from_edges(
            GraphKind::Directed,
            [
                GraphEdge::new("a", "b").unwrap(),
                GraphEdge::new("a", "c").unwrap(),
                GraphEdge::new("b", "d").unwrap(),
                GraphEdge::new("c", "d").unwrap(),
            ],
        )
        .unwrap();
        assert_eq!(topological_order(&dag).unwrap(), vec!["a", "b", "c", "d"]);

        let cycle = Graph::from_edges(
            GraphKind::Directed,
            [
                GraphEdge::new("a", "b").unwrap(),
                GraphEdge::new("b", "a").unwrap(),
            ],
        )
        .unwrap();
        assert!(topological_order(&cycle).is_err());
    }
}

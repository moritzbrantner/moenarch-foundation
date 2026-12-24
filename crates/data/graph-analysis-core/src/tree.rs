//! Spanning forests and tree analysis.

use std::collections::{BTreeMap, VecDeque};

use media_core::Result;

use crate::connectivity::weakly_connected_components;
use crate::cycle::has_cycle;
use crate::error::invalid_argument;
use crate::graph::{
    build_adjacency, ensure_node_exists, node_index, Graph, GraphEdge, GraphKind, TraversalMode,
};

#[derive(Debug, Clone, PartialEq)]
/// Data type for spanning forest.
pub struct SpanningForest {
    /// The nodes value.
    pub nodes: Vec<String>,
    /// The component count value.
    pub component_count: usize,
    /// The total weight value.
    pub total_weight: f64,
    /// The edges value.
    pub edges: Vec<GraphEdge>,
}

#[derive(Debug, Clone, PartialEq)]
/// Data type for tree analysis.
pub struct TreeAnalysis {
    /// The roots value.
    pub roots: Vec<String>,
    /// The is tree value.
    pub is_tree: bool,
    /// The is forest value.
    pub is_forest: bool,
    /// The has cycle value.
    pub has_cycle: bool,
    /// The component count value.
    pub component_count: usize,
    /// The leaves value.
    pub leaves: Vec<String>,
    /// The traversal order value.
    pub traversal_order: Vec<String>,
    /// The depths value.
    pub depths: BTreeMap<String, usize>,
    /// The parents value.
    pub parents: BTreeMap<String, Option<String>>,
}

/// Returns minimum spanning forest.
pub fn minimum_spanning_forest(graph: &Graph) -> Result<SpanningForest> {
    if graph.kind != GraphKind::Undirected {
        return Err(invalid_argument(
            "minimum spanning forest requires an undirected graph",
        ));
    }

    let (nodes, index_by_node) = node_index(graph);
    let mut edges = graph.edges.iter().collect::<Vec<_>>();
    edges.sort_by(|left, right| {
        left.weight
            .partial_cmp(&right.weight)
            .unwrap()
            .then_with(|| left.source.cmp(&right.source))
            .then_with(|| left.target.cmp(&right.target))
    });

    let mut disjoint = DisjointSet::new(nodes.len());
    let mut selected = Vec::new();
    let mut total_weight = 0.0;
    for edge in edges {
        let source = index_by_node[edge.source.as_str()];
        let target = index_by_node[edge.target.as_str()];
        if disjoint.union(source, target) {
            total_weight += edge.weight;
            selected.push((*edge).clone());
        }
    }

    Ok(SpanningForest {
        nodes,
        component_count: disjoint.components(),
        total_weight,
        edges: selected,
    })
}

/// Returns minimum spanning tree.
pub fn minimum_spanning_tree(graph: &Graph) -> Result<SpanningForest> {
    let forest = minimum_spanning_forest(graph)?;
    if !forest.nodes.is_empty() && forest.component_count != 1 {
        return Err(invalid_argument(
            "minimum spanning tree requires a connected graph",
        ));
    }
    Ok(forest)
}

/// Returns analyze tree.
pub fn analyze_tree(graph: &Graph, root: Option<&str>) -> Result<TreeAnalysis> {
    if graph.kind != GraphKind::Undirected {
        return Err(invalid_argument(
            "tree analysis requires an undirected graph",
        ));
    }
    if let Some(root) = root {
        ensure_node_exists(graph, root)?;
    }

    let (nodes, index_by_node) = node_index(graph);
    let adjacency = build_adjacency(graph, &index_by_node, TraversalMode::Native);
    let mut visited = vec![false; nodes.len()];
    let mut roots = Vec::new();
    let mut traversal_order = Vec::new();
    let mut depths = BTreeMap::new();
    let mut parents = BTreeMap::new();

    let preferred_root = root.map(|root| index_by_node[root]);
    let mut root_queue = Vec::new();
    if let Some(root_index) = preferred_root {
        root_queue.push(root_index);
    }
    for index in 0..nodes.len() {
        if Some(index) != preferred_root {
            root_queue.push(index);
        }
    }

    for root_index in root_queue {
        if visited[root_index] {
            continue;
        }
        roots.push(nodes[root_index].clone());
        let mut queue = VecDeque::from([(root_index, 0_usize, None::<usize>)]);
        visited[root_index] = true;
        while let Some((node_index, depth, parent_index)) = queue.pop_front() {
            let node = nodes[node_index].clone();
            traversal_order.push(node.clone());
            depths.insert(node.clone(), depth);
            parents.insert(
                node.clone(),
                parent_index.map(|parent| nodes[parent].clone()),
            );
            for &(neighbor, _) in &adjacency[node_index] {
                if visited[neighbor] {
                    continue;
                }
                visited[neighbor] = true;
                queue.push_back((neighbor, depth + 1, Some(node_index)));
            }
        }
    }

    let component_count = weakly_connected_components(graph).len();
    let has_cycle = has_cycle(graph);
    let leaves = nodes
        .iter()
        .enumerate()
        .filter_map(|(index, node)| (adjacency[index].len() <= 1).then_some(node.clone()))
        .collect::<Vec<_>>();

    Ok(TreeAnalysis {
        roots,
        is_tree: !nodes.is_empty() && component_count == 1 && !has_cycle,
        is_forest: !has_cycle,
        has_cycle,
        component_count,
        leaves,
        traversal_order,
        depths,
        parents,
    })
}

/// Returns whether is tree.
pub fn is_tree(graph: &Graph) -> Result<bool> {
    Ok(analyze_tree(graph, None)?.is_tree)
}

/// Returns whether is forest.
pub fn is_forest(graph: &Graph) -> Result<bool> {
    Ok(analyze_tree(graph, None)?.is_forest)
}

#[derive(Debug, Clone)]
struct DisjointSet {
    parents: Vec<usize>,
    ranks: Vec<usize>,
    components: usize,
}

impl DisjointSet {
    fn new(size: usize) -> Self {
        Self {
            parents: (0..size).collect(),
            ranks: vec![0; size],
            components: size,
        }
    }

    fn find(&mut self, index: usize) -> usize {
        if self.parents[index] != index {
            let parent = self.parents[index];
            self.parents[index] = self.find(parent);
        }
        self.parents[index]
    }

    fn union(&mut self, left: usize, right: usize) -> bool {
        let left_root = self.find(left);
        let right_root = self.find(right);
        if left_root == right_root {
            return false;
        }

        if self.ranks[left_root] < self.ranks[right_root] {
            self.parents[left_root] = right_root;
        } else if self.ranks[left_root] > self.ranks[right_root] {
            self.parents[right_root] = left_root;
        } else {
            self.parents[right_root] = left_root;
            self.ranks[left_root] += 1;
        }
        self.components -= 1;
        true
    }

    fn components(&self) -> usize {
        self.components
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_minimum_spanning_tree() {
        let graph = Graph::from_edges(
            GraphKind::Undirected,
            [
                GraphEdge::weighted("a", "b", 4.0).unwrap(),
                GraphEdge::weighted("a", "c", 1.0).unwrap(),
                GraphEdge::weighted("b", "c", 2.0).unwrap(),
                GraphEdge::weighted("b", "d", 3.0).unwrap(),
                GraphEdge::weighted("c", "d", 5.0).unwrap(),
            ],
        )
        .unwrap();

        let tree = minimum_spanning_tree(&graph).unwrap();
        assert_eq!(tree.total_weight, 6.0);
        assert_eq!(tree.edges.len(), 3);
    }

    #[test]
    fn analyzes_tree_shape() {
        let graph = Graph::from_edges(
            GraphKind::Undirected,
            [
                GraphEdge::new("root", "left").unwrap(),
                GraphEdge::new("root", "right").unwrap(),
                GraphEdge::new("left", "leaf").unwrap(),
            ],
        )
        .unwrap();

        let analysis = analyze_tree(&graph, Some("root")).unwrap();
        assert!(analysis.is_tree);
        assert_eq!(analysis.roots, vec!["root".to_string()]);
        assert_eq!(analysis.depths["leaf"], 2);
        assert_eq!(
            analysis.leaves,
            vec!["leaf".to_string(), "right".to_string()]
        );
    }
}

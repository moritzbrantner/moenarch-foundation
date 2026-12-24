#![doc = include_str!("../README.md")]

mod connectivity;
mod cycle;
mod error;
mod graph;
mod ranking;
mod shortest_path;
pub mod surface;
mod tree;

pub use connectivity::{
    connected_components, is_connected, is_strongly_connected, is_weakly_connected,
    strongly_connected_components, weakly_connected_components, GraphComponent,
};
pub use cycle::{find_cycle, has_cycle, topological_order, GraphCycle};
pub use graph::{Graph, GraphEdge, GraphKind};
pub use graph_kernels::{PageRank, PageRankConfig};
pub use ranking::page_rank;
pub use shortest_path::{shortest_path, shortest_paths_from, ShortestPath, ShortestPathTree};
pub use tree::{
    analyze_tree, is_forest, is_tree, minimum_spanning_forest, minimum_spanning_tree,
    SpanningForest, TreeAnalysis,
};

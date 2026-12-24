//! PageRank over node identifiers.

use graph_kernels::{page_rank as kernel_page_rank, PageRank, PageRankConfig};
use media_core::Result;

use crate::error::page_rank_error;
use crate::graph::{build_adjacency, node_index, Graph, TraversalMode};

/// Computes PageRank using the shared deterministic graph kernel.
pub fn page_rank(graph: &Graph, config: PageRankConfig) -> Result<PageRank<String>> {
    let (nodes, index_by_node) = node_index(graph);
    let adjacency = build_adjacency(graph, &index_by_node, TraversalMode::Native);
    let report = kernel_page_rank(
        0..nodes.len(),
        |index| adjacency[*index].iter().map(|(neighbor, _)| *neighbor),
        config,
    )
    .map_err(page_rank_error)?;
    Ok(PageRank {
        scores: report
            .scores
            .into_iter()
            .map(|(index, score)| (nodes[index].clone(), score))
            .collect(),
        iterations: report.iterations,
        residual: report.residual,
        converged: report.converged,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{GraphEdge, GraphKind};

    #[test]
    fn page_rank_reports_stable_scores_and_convergence() {
        let graph =
            Graph::from_edges(GraphKind::Directed, [GraphEdge::new("a", "b").unwrap()]).unwrap();
        let report = page_rank(&graph, PageRankConfig::default()).unwrap();
        let total: f64 = report.scores.iter().map(|(_, score)| *score).sum();
        assert!((total - 1.0).abs() < 1.0e-12);
        assert!(report.converged);
        assert!(report.scores[1].1 > report.scores[0].1);
    }
}

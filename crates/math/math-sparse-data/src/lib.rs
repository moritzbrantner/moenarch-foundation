#![doc = include_str!("../README.md")]

mod error;
mod matrix;
pub mod sparse_product;
pub mod surface;
mod vector;

pub use matrix::{CooMatrix, CsrMatrix, SparseMatrixSummary, SparseRow};
pub use sparse_product::SparseProductStats;
pub use vector::{SparseSimilarityMetric, SparseVector};

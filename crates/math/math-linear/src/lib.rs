#![doc = include_str!("../README.md")]

mod backend;
mod conversions;
mod error;
mod f64_matrix;
mod factorization;
mod kernel;
mod least_squares;
mod matrix;
mod shape;
pub mod surface;
mod svd;
mod symmetric_eigen;
#[cfg(test)]
mod test_support;
mod view;

pub use f64_matrix::{F64ColumnView, F64Matrix, F64MatrixView, F64RowView};
pub use factorization::{CholeskyDecomposition, LuDecomposition, MatrixTriangle, QrDecomposition};
pub use kernel::{Kernel1d, Kernel2d};
pub use least_squares::{LeastSquaresSolution, LinearSolveDiagnostics, MatrixConditionEstimate};
pub use matrix::F32Matrix;
pub use shape::{MatrixLayout, MatrixShape};
pub use svd::{PseudoinverseOptions, ReconstructionDiagnostics, SvdDecomposition, SvdOptions};
pub use symmetric_eigen::{
    SymmetricEigenDecomposition, SymmetricEigenDecompositionF32, SymmetricEigenOptions,
};
pub use view::{ColumnView, F32MatrixView, RowView};

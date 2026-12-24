//! The owned `f32` matrix. Its operations delegate to [`F32MatrixView`].

use media_core::Result;
use numbers_core::is_finite_f32_slice;
use vector_analysis_core::DenseVector;

use crate::error::invalid_argument;
use crate::factorization::{CholeskyDecomposition, LuDecomposition, QrDecomposition};
use crate::least_squares::{LeastSquaresSolution, LinearSolveDiagnostics, MatrixConditionEstimate};
use crate::shape::{MatrixLayout, MatrixShape};
use crate::view::{ColumnView, F32MatrixView, RowView};

#[derive(Debug, Clone, PartialEq)]
/// Owned finite `f32` matrix stored in row-major order.
pub struct F32Matrix {
    pub(crate) shape: MatrixShape,
    layout: MatrixLayout,
    pub(crate) values: Vec<f32>,
}

impl F32Matrix {
    /// Creates a row-major matrix after shape and finite-value validation.
    pub fn new(shape: MatrixShape, values: Vec<f32>) -> Result<Self> {
        let matrix = Self {
            shape,
            layout: MatrixLayout::RowMajor,
            values,
        };
        matrix.validate()?;
        Ok(matrix)
    }

    /// Creates a row-major matrix filled with zeros.
    pub fn zeros(rows: usize, cols: usize) -> Result<Self> {
        let shape = MatrixShape::new(rows, cols)?;
        Self::new(shape, vec![0.0; shape.element_count()?])
    }

    /// Creates a row-major square identity matrix.
    pub fn identity(size: usize) -> Result<Self> {
        let shape = MatrixShape::new(size, size)?;
        let mut values = vec![0.0; shape.element_count()?];
        for index in 0..size {
            values[index * size + index] = 1.0;
        }
        Self::new(shape, values)
    }

    /// Builds a matrix from compile-time-sized row arrays.
    pub fn from_rows<const R: usize, const C: usize>(rows: [[f32; C]; R]) -> Result<Self> {
        let mut values = Vec::with_capacity(R * C);
        for row in rows {
            values.extend(row);
        }
        Self::new(MatrixShape::new(R, C)?, values)
    }

    /// Creates a square matrix with the supplied finite diagonal values.
    pub fn from_diag(diagonal: &[f32]) -> Result<Self> {
        if diagonal.is_empty() {
            return Err(invalid_argument("matrix diagonal must not be empty"));
        }
        if diagonal.iter().any(|value| !value.is_finite()) {
            return Err(invalid_argument("matrix diagonal values must be finite"));
        }
        let mut matrix = Self::zeros(diagonal.len(), diagonal.len())?;
        for (index, value) in diagonal.iter().copied().enumerate() {
            matrix.values[index * diagonal.len() + index] = value;
        }
        Ok(matrix)
    }

    /// Returns the checked row and column dimensions.
    pub fn shape(&self) -> MatrixShape {
        self.shape
    }

    /// Returns the matrix storage layout.
    pub fn layout(&self) -> MatrixLayout {
        self.layout
    }

    /// Borrows the contiguous matrix values.
    pub fn values(&self) -> &[f32] {
        &self.values
    }

    /// Consumes the matrix and returns its contiguous values.
    pub fn into_values(self) -> Vec<f32> {
        self.values
    }

    /// Borrows this matrix as a view without copying values.
    pub fn as_view(&self) -> F32MatrixView<'_> {
        F32MatrixView {
            shape: self.shape,
            layout: self.layout,
            values: &self.values,
        }
    }

    /// Borrows one row, respecting the current matrix layout.
    pub fn row(&self, index: usize) -> Result<RowView<'_>> {
        self.as_view().row(index)
    }

    /// Borrows one column, respecting the current matrix layout.
    pub fn column(&self, index: usize) -> Result<ColumnView<'_>> {
        self.as_view().column(index)
    }

    /// Multiplies this matrix by `right`.
    pub fn matmul(&self, right: &F32MatrixView<'_>) -> Result<Self> {
        self.as_view().matmul(right)
    }

    /// Multiplies this matrix by a finite dense vector.
    pub fn matvec(&self, vector: &[f32]) -> Result<DenseVector> {
        self.as_view().matvec(vector)
    }

    /// Creates a transposed view without copying values.
    pub fn transpose_view(&self) -> F32MatrixView<'_> {
        self.as_view().transpose()
    }

    /// Returns a row-major owned transpose of this matrix.
    pub fn transpose_owned(&self) -> Result<Self> {
        self.as_view().transpose_owned()
    }

    /// Returns a row-major matrix whose rows have unit L2 norm.
    pub fn l2_normalize_rows(&self) -> Result<Self> {
        self.as_view().l2_normalize_rows()
    }

    /// Returns a row-major matrix whose columns have unit L2 norm.
    pub fn l2_normalize_columns(&self) -> Result<Self> {
        self.as_view().l2_normalize_columns()
    }

    /// Computes all pairwise row cosine similarities against `right`.
    pub fn pairwise_row_cosine(&self, right: &F32MatrixView<'_>) -> Result<Self> {
        self.as_view().pairwise_row_cosine(right)
    }

    /// Returns this matrix diagonal values.
    pub fn diagonal(&self) -> Result<Vec<f32>> {
        self.as_view().diagonal()
    }

    /// Computes `self * self^T`.
    pub fn gram_rows(&self) -> Result<Self> {
        self.as_view().gram_rows()
    }

    /// Computes `self^T * self`.
    pub fn gram_columns(&self) -> Result<Self> {
        self.as_view().gram_columns()
    }

    /// Returns a row-major matrix with column means subtracted.
    pub fn center_columns(&self) -> Result<Self> {
        self.as_view().center_columns()
    }

    /// Returns a row-major matrix with row means subtracted.
    pub fn center_rows(&self) -> Result<Self> {
        self.as_view().center_rows()
    }

    /// Decomposes this square matrix using LU factorization with partial pivoting.
    pub fn lu_decompose(&self) -> Result<LuDecomposition> {
        self.as_view().lu_decompose()
    }

    /// Decomposes this symmetric positive definite matrix using Cholesky factorization.
    pub fn cholesky_decompose(&self) -> Result<CholeskyDecomposition> {
        self.as_view().cholesky_decompose()
    }

    /// Decomposes this matrix with modified Gram-Schmidt QR factorization.
    pub fn qr_decompose(&self) -> Result<QrDecomposition> {
        self.as_view().qr_decompose()
    }

    /// Returns simple determinant and diagonal magnitude diagnostics.
    pub fn condition_estimate(&self) -> Result<MatrixConditionEstimate> {
        self.as_view().condition_estimate()
    }

    /// Returns a deterministic modified Gram-Schmidt rank estimate.
    pub fn rank_estimate(&self, tolerance: f32) -> Result<usize> {
        self.as_view().rank_estimate(tolerance)
    }

    /// Fits a full-column-rank least-squares model with QR factorization.
    pub fn least_squares(&self, target: &[f32], tolerance: f32) -> Result<LeastSquaresSolution> {
        self.as_view().least_squares(target, tolerance)
    }

    /// Returns deterministic linear solve diagnostics.
    pub fn solve_diagnostics(&self, tolerance: f32) -> Result<LinearSolveDiagnostics> {
        self.as_view().solve_diagnostics(tolerance)
    }

    /// Computes this square matrix determinant through LU decomposition.
    pub fn determinant(&self) -> Result<f32> {
        self.as_view().determinant()
    }

    /// Solves `A x = b` for a finite vector `b`.
    pub fn solve_vector(&self, b: &[f32]) -> Result<Vec<f32>> {
        self.as_view().solve_vector(b)
    }

    /// Solves `A X = B` for matrix `B`.
    pub fn solve_matrix(&self, b: &F32MatrixView<'_>) -> Result<Self> {
        self.as_view().solve_matrix(b)
    }

    /// Computes this square matrix inverse.
    pub fn inverse(&self) -> Result<Self> {
        self.as_view().inverse()
    }

    /// Verifies shape/value count agreement and rejects non-finite values.
    pub fn validate(&self) -> Result<()> {
        self.shape.validate()?;
        if self.values.len() != self.shape.element_count()? {
            return Err(invalid_argument(format!(
                "matrix shape expects {} values but matrix has {}",
                self.shape.element_count()?,
                self.values.len()
            )));
        }
        if !is_finite_f32_slice(&self.values) {
            return Err(invalid_argument("matrix values must be finite"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_shapes_and_stride_backed_views() {
        assert!(MatrixShape::new(0, 2).is_err());
        let matrix = F32Matrix::from_rows([[1.0, 2.0], [3.0, 4.0]]).unwrap();
        assert_eq!(
            matrix.transpose_view().row(0).unwrap().as_slice(),
            vec![1.0, 3.0]
        );
    }

    #[test]
    fn matrix_multiply_matches_expected_values() {
        let left = F32Matrix::from_rows([[1.0, 2.0], [3.0, 4.0]]).unwrap();
        let right = F32Matrix::from_rows([[2.0, 0.0], [1.0, 2.0]]).unwrap();
        let product = left.matmul(&right.as_view()).unwrap();
        assert_eq!(product.values(), &[4.0, 4.0, 10.0, 8.0]);
    }

    #[test]
    fn identity_matrix_has_unit_diagonal() {
        let matrix = F32Matrix::identity(3).unwrap();

        assert_eq!(
            matrix.values(),
            &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
        );
    }
}

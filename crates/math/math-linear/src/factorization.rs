//! LU, Cholesky, and QR factorizations and the solvers built on them.

use media_core::Result;
use vector_analysis_core::{dot, l2_norm};

use crate::backend;
use crate::error::invalid_argument;
use crate::matrix::F32Matrix;
use crate::shape::MatrixShape;
use crate::view::F32MatrixView;

impl<'a> F32MatrixView<'a> {
    /// Decomposes this square matrix using LU factorization with partial pivoting.
    pub fn lu_decompose(&self) -> Result<LuDecomposition> {
        self.validate()?;
        self.require_square("LU decomposition")?;
        backend::pure::lu_decompose(*self)
    }

    /// Decomposes this symmetric positive definite matrix using Cholesky factorization.
    pub fn cholesky_decompose(&self) -> Result<CholeskyDecomposition> {
        self.validate()?;
        self.require_square("Cholesky decomposition")?;
        let size = self.shape.rows;
        let mut lower = vec![0.0; self.shape.element_count()?];
        for row in 0..size {
            for col in 0..=row {
                let mut sum = self.get(row, col)?;
                for inner in 0..col {
                    sum -= lower[row * size + inner] * lower[col * size + inner];
                }
                if row == col {
                    if sum <= f32::EPSILON {
                        return Err(invalid_argument(
                            "Cholesky decomposition requires a positive definite matrix",
                        ));
                    }
                    lower[row * size + col] = sum.sqrt();
                } else {
                    let pivot = lower[col * size + col];
                    if pivot.abs() <= f32::EPSILON {
                        return Err(invalid_argument(
                            "Cholesky decomposition encountered a zero pivot",
                        ));
                    }
                    lower[row * size + col] = sum / pivot;
                }
            }
        }
        Ok(CholeskyDecomposition {
            lower: F32Matrix::new(self.shape, lower)?,
        })
    }

    /// Decomposes this matrix with modified Gram-Schmidt QR factorization.
    pub fn qr_decompose(&self) -> Result<QrDecomposition> {
        self.validate()?;
        if self.shape.rows < self.shape.cols {
            return Err(invalid_argument("QR decomposition requires rows >= cols"));
        }
        let rows = self.shape.rows;
        let cols = self.shape.cols;
        let mut q_columns = Vec::<Vec<f32>>::with_capacity(cols);
        let mut r_values = vec![0.0; cols * cols];
        for col in 0..cols {
            let mut v = self.column(col)?.as_slice();
            for prev in 0..col {
                let q = &q_columns[prev];
                let r = dot(q, &v)?;
                r_values[prev * cols + col] = r;
                for row in 0..rows {
                    v[row] -= r * q[row];
                }
            }
            let norm = l2_norm(&v)?;
            if norm <= f32::EPSILON {
                return Err(invalid_argument(
                    "QR decomposition requires full column rank",
                ));
            }
            r_values[col * cols + col] = norm;
            for value in &mut v {
                *value /= norm;
            }
            q_columns.push(v);
        }
        let mut q_values = vec![0.0; rows * cols];
        for row in 0..rows {
            for col in 0..cols {
                q_values[row * cols + col] = q_columns[col][row];
            }
        }
        Ok(QrDecomposition {
            q: F32Matrix::new(MatrixShape::new(rows, cols)?, q_values)?,
            r: F32Matrix::new(MatrixShape::new(cols, cols)?, r_values)?,
        })
    }

    /// Computes this square matrix determinant through LU decomposition.
    pub fn determinant(&self) -> Result<f32> {
        self.lu_decompose()?.determinant()
    }

    /// Solves `A x = b` for a finite vector `b`.
    pub fn solve_vector(&self, b: &[f32]) -> Result<Vec<f32>> {
        self.lu_decompose()?.solve_vector(b)
    }

    /// Solves `A X = B` for matrix `B`.
    pub fn solve_matrix(&self, b: &F32MatrixView<'_>) -> Result<F32Matrix> {
        self.lu_decompose()?.solve_matrix(b)
    }

    /// Computes this square matrix inverse.
    pub fn inverse(&self) -> Result<F32Matrix> {
        let identity = F32Matrix::identity(self.shape.rows)?;
        self.solve_matrix(&identity.as_view())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Matrix triangle selector for decomposed matrices.
pub enum MatrixTriangle {
    /// Unit diagonal lower triangular factor.
    Lower,
    /// Upper triangular factor.
    Upper,
}

#[derive(Debug, Clone, PartialEq)]
/// LU decomposition with partial pivoting for a finite square `f32` matrix.
pub struct LuDecomposition {
    shape: MatrixShape,
    lu: Vec<f32>,
    pivots: Vec<usize>,
    swap_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
/// Cholesky decomposition `A = L * L^T`.
pub struct CholeskyDecomposition {
    /// Lower triangular factor.
    pub lower: F32Matrix,
}

#[derive(Debug, Clone, PartialEq)]
/// Thin QR decomposition `A = Q * R`.
pub struct QrDecomposition {
    /// Matrix with orthonormal columns.
    pub q: F32Matrix,
    /// Upper triangular factor.
    pub r: F32Matrix,
}

impl LuDecomposition {
    pub(crate) fn new(
        shape: MatrixShape,
        lu: Vec<f32>,
        pivots: Vec<usize>,
        swap_count: usize,
    ) -> Self {
        Self {
            shape,
            lu,
            pivots,
            swap_count,
        }
    }

    /// Returns the square decomposition shape.
    pub fn shape(&self) -> MatrixShape {
        self.shape
    }

    /// Returns the row permutation after partial pivoting.
    pub fn pivots(&self) -> &[usize] {
        &self.pivots
    }

    /// Returns the number of pivot row swaps performed.
    pub fn swap_count(&self) -> usize {
        self.swap_count
    }

    /// Computes the determinant from the upper-triangular diagonal and swap parity.
    pub fn determinant(&self) -> Result<f32> {
        self.validate()?;
        let size = self.shape.rows;
        let mut determinant = if self.swap_count.is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        for index in 0..size {
            determinant *= self.lu[index * size + index];
        }
        if !determinant.is_finite() {
            return Err(invalid_argument(
                "matrix determinant produced a non-finite value",
            ));
        }
        Ok(determinant)
    }

    /// Solves `A x = b` for a finite vector `b`.
    pub fn solve_vector(&self, b: &[f32]) -> Result<Vec<f32>> {
        self.validate()?;
        let size = self.shape.rows;
        if b.len() != size {
            return Err(invalid_argument(
                "linear solve vector length is incompatible",
            ));
        }
        if b.iter().any(|value| !value.is_finite()) {
            return Err(invalid_argument("linear solve values must be finite"));
        }

        let mut y = vec![0.0; size];
        for row in 0..size {
            let mut sum = b[self.pivots[row]];
            for (col, value) in y.iter().enumerate().take(row) {
                sum -= self.lu[row * size + col] * value;
            }
            y[row] = sum;
        }

        let tolerance = backend::pure::pivot_tolerance(&self.lu);
        let mut x = vec![0.0; size];
        for row in (0..size).rev() {
            let mut sum = y[row];
            for (col, value) in x.iter().enumerate().take(size).skip(row + 1) {
                sum -= self.lu[row * size + col] * value;
            }
            let pivot = self.lu[row * size + row];
            if pivot.abs() <= tolerance {
                return Err(invalid_argument("matrix is singular or near-singular"));
            }
            x[row] = sum / pivot;
        }
        if x.iter().any(|value| !value.is_finite()) {
            return Err(invalid_argument("linear solve produced non-finite values"));
        }
        Ok(x)
    }

    /// Solves `A X = B` for a finite matrix `B`.
    pub fn solve_matrix(&self, b: &F32MatrixView<'_>) -> Result<F32Matrix> {
        self.validate()?;
        b.validate()?;
        if b.shape.rows != self.shape.rows {
            return Err(invalid_argument(
                "linear solve matrix rows are incompatible",
            ));
        }
        let shape = MatrixShape::new(self.shape.rows, b.shape.cols)?;
        let mut values = vec![0.0; shape.element_count()?];
        for col in 0..b.shape.cols {
            let rhs = b.column(col)?.as_slice();
            let solution = self.solve_vector(&rhs)?;
            for row in 0..shape.rows {
                values[row * shape.cols + col] = solution[row];
            }
        }
        F32Matrix::new(shape, values)
    }

    /// Extracts the unit diagonal lower triangular factor.
    pub fn lower_matrix(&self) -> Result<F32Matrix> {
        self.triangle_matrix(MatrixTriangle::Lower)
    }

    /// Extracts the upper triangular factor.
    pub fn upper_matrix(&self) -> Result<F32Matrix> {
        self.triangle_matrix(MatrixTriangle::Upper)
    }

    fn triangle_matrix(&self, triangle: MatrixTriangle) -> Result<F32Matrix> {
        self.validate()?;
        let size = self.shape.rows;
        let mut values = vec![0.0; self.shape.element_count()?];
        for row in 0..size {
            for col in 0..size {
                values[row * size + col] = match triangle {
                    MatrixTriangle::Lower if row > col => self.lu[row * size + col],
                    MatrixTriangle::Lower if row == col => 1.0,
                    MatrixTriangle::Upper if row <= col => self.lu[row * size + col],
                    _ => 0.0,
                };
            }
        }
        F32Matrix::new(self.shape, values)
    }

    fn validate(&self) -> Result<()> {
        self.shape.validate()?;
        if self.shape.rows != self.shape.cols {
            return Err(invalid_argument(
                "LU decomposition requires a square matrix",
            ));
        }
        if self.lu.len() != self.shape.element_count()? {
            return Err(invalid_argument(
                "LU decomposition values do not match shape",
            ));
        }
        if self.pivots.len() != self.shape.rows {
            return Err(invalid_argument(
                "LU decomposition pivots do not match shape",
            ));
        }
        if self.lu.iter().any(|value| !value.is_finite()) {
            return Err(invalid_argument("LU decomposition values must be finite"));
        }
        Ok(())
    }
}

impl CholeskyDecomposition {
    /// Solves `A x = b` using `A = L * L^T`.
    pub fn solve_vector(&self, b: &[f32]) -> Result<Vec<f32>> {
        self.lower.validate()?;
        let shape = self.lower.shape();
        if shape.rows != shape.cols {
            return Err(invalid_argument(
                "Cholesky solve requires a square lower factor",
            ));
        }
        if b.len() != shape.rows {
            return Err(invalid_argument(
                "Cholesky solve vector length is incompatible",
            ));
        }
        if b.iter().any(|value| !value.is_finite()) {
            return Err(invalid_argument("Cholesky solve values must be finite"));
        }
        let size = shape.rows;
        let lower = self.lower.as_view();
        let mut y = vec![0.0; size];
        for row in 0..size {
            let mut sum = b[row];
            for (col, value) in y.iter().enumerate().take(row) {
                sum -= lower.get(row, col)? * value;
            }
            let pivot = lower.get(row, row)?;
            if pivot <= f32::EPSILON {
                return Err(invalid_argument(
                    "Cholesky solve requires positive diagonal pivots",
                ));
            }
            y[row] = sum / pivot;
        }
        let mut x = vec![0.0; size];
        for row in (0..size).rev() {
            let mut sum = y[row];
            for (col, value) in x.iter().enumerate().take(size).skip(row + 1) {
                sum -= lower.get(col, row)? * value;
            }
            let pivot = lower.get(row, row)?;
            if pivot <= f32::EPSILON {
                return Err(invalid_argument(
                    "Cholesky solve requires positive diagonal pivots",
                ));
            }
            x[row] = sum / pivot;
        }
        if x.iter().any(|value| !value.is_finite()) {
            return Err(invalid_argument(
                "Cholesky solve produced non-finite values",
            ));
        }
        Ok(x)
    }

    /// Solves `A X = B` using `A = L * L^T`.
    pub fn solve_matrix(&self, b: &F32MatrixView<'_>) -> Result<F32Matrix> {
        self.lower.validate()?;
        b.validate()?;
        let shape = self.lower.shape();
        if b.shape.rows != shape.rows {
            return Err(invalid_argument(
                "Cholesky solve matrix rows are incompatible",
            ));
        }
        let output_shape = MatrixShape::new(shape.rows, b.shape.cols)?;
        let mut values = vec![0.0; output_shape.element_count()?];
        for col in 0..b.shape.cols {
            let rhs = b.column(col)?.as_slice();
            let solution = self.solve_vector(&rhs)?;
            for row in 0..output_shape.rows {
                values[row * output_shape.cols + col] = solution[row];
            }
        }
        F32Matrix::new(output_shape, values)
    }

    /// Computes `ln(det(A))` from `A = L * L^T`.
    pub fn log_determinant(&self) -> Result<f32> {
        self.lower.validate()?;
        let shape = self.lower.shape();
        if shape.rows != shape.cols {
            return Err(invalid_argument(
                "Cholesky log determinant requires a square lower factor",
            ));
        }
        let mut sum = 0.0;
        for index in 0..shape.rows {
            let diagonal = self.lower.as_view().get(index, index)?;
            if diagonal <= 0.0 {
                return Err(invalid_argument(
                    "Cholesky log determinant requires positive diagonal entries",
                ));
            }
            sum += diagonal.ln();
        }
        let log_determinant = 2.0 * sum;
        if !log_determinant.is_finite() {
            return Err(invalid_argument(
                "Cholesky log determinant produced a non-finite value",
            ));
        }
        Ok(log_determinant)
    }
}

impl QrDecomposition {
    /// Solves a full-column-rank least-squares target with this QR factorization.
    pub fn solve_least_squares(&self, target: &[f32]) -> Result<Vec<f32>> {
        self.q.validate()?;
        self.r.validate()?;
        if target.len() != self.q.shape().rows {
            return Err(invalid_argument(
                "QR least-squares target length must match Q rows",
            ));
        }
        if target.iter().any(|value| !value.is_finite()) {
            return Err(invalid_argument(
                "QR least-squares target values must be finite",
            ));
        }
        if self.r.shape().rows != self.r.shape().cols || self.r.shape().cols != self.q.shape().cols
        {
            return Err(invalid_argument("QR least-squares shapes are incompatible"));
        }
        let q_t_y = self.q.as_view().transpose().matvec(target)?.into_values();
        let cols = self.r.shape().cols;
        let mut coefficients = vec![0.0; cols];
        for row in (0..cols).rev() {
            let mut sum = q_t_y[row];
            for (col, coefficient) in coefficients.iter().enumerate().take(cols).skip(row + 1) {
                sum -= self.r.as_view().get(row, col)? * coefficient;
            }
            let pivot = self.r.as_view().get(row, row)?;
            if pivot.abs() <= f32::EPSILON {
                return Err(invalid_argument(
                    "QR least-squares encountered a zero pivot",
                ));
            }
            coefficients[row] = sum / pivot;
        }
        if coefficients.iter().any(|value| !value.is_finite()) {
            return Err(invalid_argument(
                "QR least-squares produced non-finite coefficients",
            ));
        }
        Ok(coefficients)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::assert_close;

    #[test]
    fn lu_determinant_works_for_small_matrices() {
        let matrix_2x2 = F32Matrix::from_rows([[2.0, 1.0], [1.0, 3.0]]).unwrap();
        assert_close(matrix_2x2.determinant().unwrap(), 5.0);

        let matrix_3x3 =
            F32Matrix::from_rows([[6.0, 1.0, 1.0], [4.0, -2.0, 5.0], [2.0, 8.0, 7.0]]).unwrap();
        assert_close(matrix_3x3.determinant().unwrap(), -306.0);
    }

    #[test]
    fn solving_vector_returns_expected_values() {
        let matrix = F32Matrix::from_rows([[2.0, 1.0], [1.0, 3.0]]).unwrap();
        let solution = matrix.solve_vector(&[1.0, 2.0]).unwrap();

        assert_close(solution[0], 0.2);
        assert_close(solution[1], 0.6);
    }

    #[test]
    fn matrix_inverse_multiplies_to_identity() {
        let matrix = F32Matrix::from_rows([[4.0, 7.0], [2.0, 6.0]]).unwrap();
        let inverse = matrix.inverse().unwrap();
        let product = matrix.matmul(&inverse.as_view()).unwrap();

        assert_close(product.as_view().get(0, 0).unwrap(), 1.0);
        assert_close(product.as_view().get(0, 1).unwrap(), 0.0);
        assert_close(product.as_view().get(1, 0).unwrap(), 0.0);
        assert_close(product.as_view().get(1, 1).unwrap(), 1.0);
    }

    #[test]
    fn singular_matrix_returns_error() {
        let matrix = F32Matrix::from_rows([[1.0, 2.0], [2.0, 4.0]]).unwrap();

        assert!(matrix.lu_decompose().is_err());
        assert!(matrix.inverse().is_err());
    }

    #[test]
    fn pivoting_handles_zero_initial_pivot() {
        let matrix = F32Matrix::from_rows([[0.0, 2.0], [1.0, 3.0]]).unwrap();
        let decomposition = matrix.lu_decompose().unwrap();
        let solution = decomposition.solve_vector(&[4.0, 5.0]).unwrap();

        assert_eq!(decomposition.swap_count(), 1);
        assert_close(decomposition.determinant().unwrap(), -2.0);
        assert_close(solution[0], -1.0);
        assert_close(solution[1], 2.0);
    }

    #[test]
    fn cholesky_reconstructs_spd_matrix() {
        let matrix = F32Matrix::from_rows([[4.0, 2.0], [2.0, 3.0]]).unwrap();
        let decomposition = matrix.cholesky_decompose().unwrap();
        let reconstructed = decomposition
            .lower
            .matmul(&decomposition.lower.transpose_view())
            .unwrap();
        for (actual, expected) in reconstructed.values().iter().zip(matrix.values()) {
            assert_close(*actual, *expected);
        }
    }

    #[test]
    fn qr_reconstructs_and_q_is_orthogonal() {
        let matrix = F32Matrix::from_rows([[1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]).unwrap();
        let decomposition = matrix.qr_decompose().unwrap();
        let reconstructed = decomposition.q.matmul(&decomposition.r.as_view()).unwrap();
        for (actual, expected) in reconstructed.values().iter().zip(matrix.values()) {
            assert_close(*actual, *expected);
        }
        let q_t_q = decomposition.q.as_view().gram_columns().unwrap();
        assert_close(q_t_q.as_view().get(0, 0).unwrap(), 1.0);
        assert_close(q_t_q.as_view().get(1, 1).unwrap(), 1.0);
        assert_close(q_t_q.as_view().get(0, 1).unwrap(), 0.0);
    }

    #[test]
    fn cholesky_solve_reconstructs_rhs() {
        let matrix = F32Matrix::from_rows([[4.0, 2.0], [2.0, 3.0]]).unwrap();
        let decomposition = matrix.cholesky_decompose().unwrap();
        let solution = decomposition.solve_vector(&[6.0, 5.0]).unwrap();
        let reconstructed = matrix.matvec(&solution).unwrap().into_values();

        assert_close(reconstructed[0], 6.0);
        assert_close(reconstructed[1], 5.0);
    }

    #[test]
    fn cholesky_log_determinant_matches_determinant() {
        let matrix = F32Matrix::from_rows([[4.0, 2.0], [2.0, 3.0]]).unwrap();
        let decomposition = matrix.cholesky_decompose().unwrap();
        let log_determinant = decomposition.log_determinant().unwrap();

        assert_close(log_determinant.exp(), matrix.determinant().unwrap());
    }
}

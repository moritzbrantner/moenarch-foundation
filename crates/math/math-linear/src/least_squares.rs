//! Least squares, rank, conditioning, and solve diagnostics.

use media_core::Result;
use vector_analysis_core::{dot, l2_norm};

use crate::error::invalid_argument;
use crate::view::F32MatrixView;

#[derive(Debug, Clone, PartialEq)]
/// Least-squares solution and residual diagnostics for a full-column-rank design.
pub struct LeastSquaresSolution {
    /// Fitted coefficients, one per design column.
    pub coefficients: Vec<f32>,
    /// Fitted target values.
    pub fitted: Vec<f32>,
    /// Residuals as `target - fitted`.
    pub residuals: Vec<f32>,
    /// Sum of squared residuals.
    pub residual_sum_squares: f32,
    /// Estimated matrix rank.
    pub rank: usize,
    /// Number of design rows.
    pub observations: usize,
    /// Number of design columns.
    pub predictors: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Deterministic solve diagnostics for dense finite matrices.
pub struct LinearSolveDiagnostics {
    /// Determinant when the matrix is square.
    pub determinant: Option<f32>,
    /// Tolerance-aware rank estimate.
    pub rank: usize,
    /// Ratio of smallest to largest LU diagonal pivot magnitude, when available.
    pub pivot_ratio: Option<f32>,
    /// Number of matrix rows.
    pub observations: usize,
    /// Number of matrix columns.
    pub predictors: usize,
}

impl<'a> F32MatrixView<'a> {
    /// Returns simple determinant and diagonal magnitude diagnostics.
    pub fn condition_estimate(&self) -> Result<MatrixConditionEstimate> {
        self.validate()?;
        self.require_square("condition estimate")?;
        let decomposition = self.lu_decompose()?;
        let diagonal = decomposition.upper_matrix()?.diagonal()?;
        let mut diagonal_min_abs = f32::INFINITY;
        let mut diagonal_max_abs = 0.0_f32;
        for value in diagonal {
            diagonal_min_abs = diagonal_min_abs.min(value.abs());
            diagonal_max_abs = diagonal_max_abs.max(value.abs());
        }
        Ok(MatrixConditionEstimate {
            determinant: decomposition.determinant()?,
            diagonal_min_abs,
            diagonal_max_abs,
        })
    }

    /// Returns a deterministic modified Gram-Schmidt rank estimate.
    pub fn rank_estimate(&self, tolerance: f32) -> Result<usize> {
        self.validate()?;
        let tolerance = resolve_rank_tolerance(self, tolerance)?;
        let rows = self.shape.rows;
        let cols = self.shape.cols;
        let mut basis = Vec::<Vec<f32>>::with_capacity(rows.min(cols));
        for col in 0..cols {
            let mut residual = self.column(col)?.as_slice();
            for q in &basis {
                let projection = dot(q, &residual)?;
                for row in 0..rows {
                    residual[row] -= projection * q[row];
                }
            }
            let norm = l2_norm(&residual)?;
            if norm > tolerance {
                for value in &mut residual {
                    *value /= norm;
                }
                basis.push(residual);
            }
        }
        Ok(basis.len())
    }

    /// Fits a full-column-rank least-squares model with QR factorization.
    pub fn least_squares(&self, target: &[f32], tolerance: f32) -> Result<LeastSquaresSolution> {
        self.validate()?;
        if target.len() != self.shape.rows {
            return Err(invalid_argument(
                "least-squares target length must match matrix rows",
            ));
        }
        if target.iter().any(|value| !value.is_finite()) {
            return Err(invalid_argument(
                "least-squares target values must be finite",
            ));
        }
        let rank = self.rank_estimate(tolerance)?;
        if rank < self.shape.cols {
            return Err(invalid_argument(
                "least-squares requires a full-column-rank matrix",
            ));
        }
        let qr = self.qr_decompose()?;
        let coefficients = qr.solve_least_squares(target)?;
        let fitted = self.matvec(&coefficients)?.into_values();
        let residuals = target
            .iter()
            .zip(&fitted)
            .map(|(actual, fitted)| actual - fitted)
            .collect::<Vec<_>>();
        let residual_sum_squares = residuals.iter().map(|value| value * value).sum::<f32>();
        if !residual_sum_squares.is_finite() {
            return Err(invalid_argument(
                "least-squares residual sum of squares is non-finite",
            ));
        }
        Ok(LeastSquaresSolution {
            coefficients,
            fitted,
            residuals,
            residual_sum_squares,
            rank,
            observations: self.shape.rows,
            predictors: self.shape.cols,
        })
    }

    /// Returns deterministic linear solve diagnostics.
    pub fn solve_diagnostics(&self, tolerance: f32) -> Result<LinearSolveDiagnostics> {
        self.validate()?;
        let rank = self.rank_estimate(tolerance)?;
        let (determinant, pivot_ratio) = if self.is_square() {
            let condition = self.condition_estimate()?;
            (Some(condition.determinant), condition.pivot_ratio())
        } else {
            (None, None)
        };
        Ok(LinearSolveDiagnostics {
            determinant,
            rank,
            pivot_ratio,
            observations: self.shape.rows,
            predictors: self.shape.cols,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Simple square-matrix determinant and diagonal magnitude diagnostics.
pub struct MatrixConditionEstimate {
    /// Determinant computed through LU decomposition.
    pub determinant: f32,
    /// Smallest absolute upper-triangular diagonal entry.
    pub diagonal_min_abs: f32,
    /// Largest absolute upper-triangular diagonal entry.
    pub diagonal_max_abs: f32,
}

impl MatrixConditionEstimate {
    /// Returns `min_abs_pivot / max_abs_pivot` when a non-zero pivot range is available.
    pub fn pivot_ratio(&self) -> Option<f32> {
        if self.diagonal_max_abs > 0.0 && self.diagonal_min_abs.is_finite() {
            Some(self.diagonal_min_abs / self.diagonal_max_abs)
        } else {
            None
        }
    }
}

fn resolve_rank_tolerance(matrix: &F32MatrixView<'_>, tolerance: f32) -> Result<f32> {
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(invalid_argument(
            "rank tolerance must be finite and non-negative",
        ));
    }
    if tolerance > 0.0 {
        return Ok(tolerance);
    }
    let mut max_column_l2_norm = 0.0_f32;
    for col in 0..matrix.shape.cols {
        max_column_l2_norm = max_column_l2_norm.max(l2_norm(&matrix.column(col)?.as_slice())?);
    }
    Ok(f32::EPSILON * matrix.shape.rows.max(matrix.shape.cols) as f32 * max_column_l2_norm)
}

#[cfg(test)]
mod tests {

    use crate::matrix::F32Matrix;
    use crate::test_support::assert_close;

    #[test]
    fn qr_least_squares_recovers_exact_coefficients() {
        let design =
            F32Matrix::from_rows([[1.0, 1.0], [1.0, 2.0], [1.0, 3.0], [1.0, 4.0]]).unwrap();
        let solution = design.least_squares(&[3.0, 5.0, 7.0, 9.0], 0.0).unwrap();

        assert_close(solution.coefficients[0], 1.0);
        assert_close(solution.coefficients[1], 2.0);
        assert!(solution.residual_sum_squares < 1.0e-8);
        assert_eq!(solution.rank, 2);
        assert_eq!(solution.observations, 4);
        assert_eq!(solution.predictors, 2);
    }

    #[test]
    fn least_squares_rejects_rank_deficient_design() {
        let design =
            F32Matrix::from_rows([[1.0, 2.0], [2.0, 4.0], [3.0, 6.0], [4.0, 8.0]]).unwrap();

        assert!(design.least_squares(&[1.0, 2.0, 3.0, 4.0], 0.0).is_err());
    }

    #[test]
    fn rank_estimate_handles_full_and_dependent_columns() {
        let full_rank = F32Matrix::from_rows([[1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]).unwrap();
        let dependent =
            F32Matrix::from_rows([[1.0, 2.0], [2.0, 4.0], [3.0, 6.0], [4.0, 8.0]]).unwrap();

        assert_eq!(full_rank.rank_estimate(0.0).unwrap(), 2);
        assert_eq!(dependent.rank_estimate(0.0).unwrap(), 1);
    }

    #[test]
    fn least_squares_rejects_invalid_inputs() {
        let design = F32Matrix::from_rows([[1.0, 1.0], [1.0, 2.0], [1.0, 3.0]]).unwrap();

        assert!(design.least_squares(&[1.0, 2.0], 0.0).is_err());
        assert!(design.least_squares(&[1.0, f32::NAN, 3.0], 0.0).is_err());
        assert!(design.least_squares(&[1.0, 2.0, 3.0], -1.0).is_err());
        assert!(design
            .least_squares(&[1.0, 2.0, 3.0], f32::INFINITY)
            .is_err());
    }

    #[test]
    fn condition_estimate_reports_diagonal_range() {
        let matrix = F32Matrix::from_rows([[2.0, 1.0], [1.0, 3.0]]).unwrap();
        let estimate = matrix.condition_estimate().unwrap();
        assert_close(estimate.determinant, 5.0);
        assert!(estimate.diagonal_min_abs > 0.0);
        assert!(estimate.diagonal_max_abs >= estimate.diagonal_min_abs);
        assert!(estimate.pivot_ratio().unwrap() > 0.0);
    }
}

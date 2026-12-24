//! Double-precision normalization, PCA, and least squares behind the JSON operations.
//!
//! Errors are the surface's `invalid request` strings, so this stays private to the surface.

use math_linear::{F64Matrix, MatrixShape, PseudoinverseOptions, SvdOptions};

use crate::VarianceMode;

use super::surface_invalid_request;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct OlsRegressionF64 {
    pub(super) coefficients: Vec<f64>,
    pub(super) fitted: Vec<f64>,
    pub(super) residuals: Vec<f64>,
    pub(super) r_squared: f64,
    pub(super) observations: usize,
    pub(super) predictors: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct OlsRegressionDiagnosticsF64 {
    pub(super) regression: OlsRegressionF64,
    pub(super) root_mean_squared_error: f64,
    pub(super) adjusted_r_squared: f64,
    pub(super) degrees_of_freedom: usize,
    pub(super) standard_errors: Vec<Option<f64>>,
    pub(super) t_statistics: Vec<Option<f64>>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct PcaSvdModel {
    mean: Vec<f64>,
    components: F64Matrix,
    explained_variance: Vec<f64>,
    explained_variance_ratio: Vec<f64>,
    singular_values: Vec<f64>,
}

impl PcaSvdModel {
    pub(super) fn mean(&self) -> &[f64] {
        &self.mean
    }

    pub(super) fn components(&self) -> &F64Matrix {
        &self.components
    }

    pub(super) fn explained_variance(&self) -> &[f64] {
        &self.explained_variance
    }

    pub(super) fn explained_variance_ratio(&self) -> &[f64] {
        &self.explained_variance_ratio
    }

    pub(super) fn singular_values(&self) -> &[f64] {
        &self.singular_values
    }

    pub(super) fn transform(&self, matrix: &F64Matrix) -> Result<F64Matrix, String> {
        if matrix.shape().cols != self.mean.len() {
            return Err(
                "invalid request: PCA transform dimensions must match input columns".to_string(),
            );
        }
        let mut centered = Vec::with_capacity(matrix.values().len());
        for row in 0..matrix.shape().rows {
            for (col, mean) in self.mean.iter().enumerate() {
                centered.push(
                    matrix
                        .as_view()
                        .get(row, col)
                        .map_err(surface_invalid_request)?
                        - mean,
                );
            }
        }
        let centered = F64Matrix::new(matrix.shape(), centered).map_err(surface_invalid_request)?;
        centered
            .matmul(&self.components.as_view().transpose())
            .map_err(surface_invalid_request)
    }
}

pub(super) fn column_std_devs(matrix: &F64Matrix, means: &[f64]) -> Result<Vec<f64>, String> {
    let rows = matrix.shape().rows;
    let cols = matrix.shape().cols;
    let mut values = vec![0.0; cols];
    for row in 0..rows {
        for col in 0..cols {
            let centered = matrix
                .as_view()
                .get(row, col)
                .map_err(surface_invalid_request)?
                - means[col];
            values[col] += centered * centered;
        }
    }
    for value in &mut values {
        *value = (*value / rows as f64).sqrt().max(f64::EPSILON);
    }
    Ok(values)
}

pub(super) fn normalize_z_score(
    matrix: &F64Matrix,
    means: &[f64],
    std_devs: &[f64],
) -> Result<F64Matrix, String> {
    let mut values = Vec::with_capacity(matrix.values().len());
    for row in 0..matrix.shape().rows {
        for col in 0..matrix.shape().cols {
            values.push(
                (matrix
                    .as_view()
                    .get(row, col)
                    .map_err(surface_invalid_request)?
                    - means[col])
                    / std_devs[col],
            );
        }
    }
    F64Matrix::new(matrix.shape(), values).map_err(surface_invalid_request)
}

pub(super) fn column_ranges(matrix: &F64Matrix) -> Result<Vec<(f64, f64)>, String> {
    let cols = matrix.shape().cols;
    let mut ranges = vec![(f64::INFINITY, f64::NEG_INFINITY); cols];
    for row in 0..matrix.shape().rows {
        for (col, range) in ranges.iter_mut().enumerate() {
            let value = matrix
                .as_view()
                .get(row, col)
                .map_err(surface_invalid_request)?;
            range.0 = range.0.min(value);
            range.1 = range.1.max(value);
        }
    }
    Ok(ranges)
}

pub(super) fn normalize_min_max(
    matrix: &F64Matrix,
    ranges: &[(f64, f64)],
) -> Result<F64Matrix, String> {
    let mut values = Vec::with_capacity(matrix.values().len());
    for row in 0..matrix.shape().rows {
        for (col, (min, max)) in ranges.iter().enumerate() {
            let denom = (max - min).max(f64::EPSILON);
            values.push(
                (matrix
                    .as_view()
                    .get(row, col)
                    .map_err(surface_invalid_request)?
                    - min)
                    / denom,
            );
        }
    }
    F64Matrix::new(matrix.shape(), values).map_err(surface_invalid_request)
}

pub(super) fn covariance_matrix_f64(
    matrix: &F64Matrix,
    means: &[f64],
    mode: VarianceMode,
) -> Result<F64Matrix, String> {
    let rows = matrix.shape().rows;
    let cols = matrix.shape().cols;
    let denom = match mode {
        VarianceMode::Population => rows as f64,
        VarianceMode::Sample if rows > 1 => (rows - 1) as f64,
        VarianceMode::Sample => {
            return Err("invalid request: sample covariance requires at least two rows".to_string())
        }
    };
    let mut values = vec![0.0; cols * cols];
    for row_var in 0..cols {
        for col_var in 0..cols {
            let mut sum = 0.0;
            for obs in 0..rows {
                sum += (matrix
                    .as_view()
                    .get(obs, row_var)
                    .map_err(surface_invalid_request)?
                    - means[row_var])
                    * (matrix
                        .as_view()
                        .get(obs, col_var)
                        .map_err(surface_invalid_request)?
                        - means[col_var]);
            }
            values[row_var * cols + col_var] = sum / denom;
        }
    }
    F64Matrix::new(
        MatrixShape::new(cols, cols).map_err(surface_invalid_request)?,
        values,
    )
    .map_err(surface_invalid_request)
}

pub(super) fn correlation_matrix_f64(covariance: &F64Matrix) -> Result<F64Matrix, String> {
    let dims = covariance.shape().rows;
    let mut values = vec![0.0; dims * dims];
    for row in 0..dims {
        let row_std = covariance
            .as_view()
            .get(row, row)
            .map_err(surface_invalid_request)?
            .max(0.0)
            .sqrt();
        for col in 0..dims {
            let col_std = covariance
                .as_view()
                .get(col, col)
                .map_err(surface_invalid_request)?
                .max(0.0)
                .sqrt();
            let denom = (row_std * col_std).max(f64::EPSILON);
            values[row * dims + col] = covariance
                .as_view()
                .get(row, col)
                .map_err(surface_invalid_request)?
                / denom;
        }
    }
    F64Matrix::new(
        MatrixShape::new(dims, dims).map_err(surface_invalid_request)?,
        values,
    )
    .map_err(surface_invalid_request)
}

pub(super) fn pca_svd(matrix: &F64Matrix, component_count: usize) -> Result<PcaSvdModel, String> {
    if component_count == 0 || component_count > matrix.shape().cols {
        return Err("invalid request: componentCount must be greater than zero and not exceed matrix column count".to_string());
    }
    let mean = matrix
        .as_view()
        .column_means()
        .map_err(surface_invalid_request)?;
    let centered = matrix.center_columns().map_err(surface_invalid_request)?;
    let svd = centered
        .svd(SvdOptions {
            compute_factors: true,
            ..SvdOptions::default()
        })
        .map_err(surface_invalid_request)?;
    let vt = svd
        .vt
        .as_ref()
        .ok_or_else(|| "invalid request: PCA SVD factors missing".to_string())?;
    let cols = matrix.shape().cols;
    let rows = matrix.shape().rows;
    let mut component_values = Vec::with_capacity(component_count * cols);
    for component in 0..component_count {
        for col in 0..cols {
            component_values.push(
                vt.as_view()
                    .get(component, col)
                    .map_err(surface_invalid_request)?,
            );
        }
    }
    let denom = rows.saturating_sub(1).max(1) as f64;
    let explained_variance = svd
        .singular_values
        .iter()
        .take(component_count)
        .map(|value| value * value / denom)
        .collect::<Vec<_>>();
    let total_variance = svd
        .singular_values
        .iter()
        .map(|value| value * value / denom)
        .sum::<f64>()
        .max(f64::EPSILON);
    let explained_variance_ratio = explained_variance
        .iter()
        .map(|value| value / total_variance)
        .collect::<Vec<_>>();
    Ok(PcaSvdModel {
        mean,
        components: F64Matrix::new(
            MatrixShape::new(component_count, cols).map_err(surface_invalid_request)?,
            component_values,
        )
        .map_err(surface_invalid_request)?,
        explained_variance,
        explained_variance_ratio,
        singular_values: svd
            .singular_values
            .into_iter()
            .take(component_count)
            .collect(),
    })
}

pub(super) fn ordinary_least_squares_f64(
    design: &F64Matrix,
    target: &[f64],
    tolerance: f64,
) -> Result<OlsRegressionF64, String> {
    validate_ols_inputs(design, target, tolerance)?;
    let coefficients = design
        .pseudoinverse(PseudoinverseOptions {
            tolerance: (tolerance > 0.0).then_some(tolerance),
            ..PseudoinverseOptions::default()
        })
        .map_err(surface_invalid_request)?
        .matvec(target)
        .map_err(surface_invalid_request)?;
    ols_from_coefficients(design, target, coefficients)
}

pub(super) fn ordinary_least_squares_diagnostics_f64(
    design: &F64Matrix,
    target: &[f64],
    tolerance: f64,
) -> Result<OlsRegressionDiagnosticsF64, String> {
    validate_ols_inputs(design, target, tolerance)?;
    let rank = design
        .numerical_rank((tolerance > 0.0).then_some(tolerance))
        .map_err(surface_invalid_request)?;
    if rank < design.shape().cols {
        return Err(
            "invalid request: regression diagnostics requires an identifiable full-rank design"
                .to_string(),
        );
    }
    let regression = ordinary_least_squares_f64(design, target, tolerance)?;
    let residual_sum_squares = regression
        .residuals
        .iter()
        .map(|value| value * value)
        .sum::<f64>();
    let degrees_of_freedom = regression
        .observations
        .saturating_sub(regression.predictors);
    let mean_squared_error = if degrees_of_freedom > 0 {
        residual_sum_squares / degrees_of_freedom as f64
    } else {
        0.0
    };
    let root_mean_squared_error = mean_squared_error.sqrt();
    let adjusted_r_squared = if regression.observations > regression.predictors + 1 {
        1.0 - (1.0 - regression.r_squared) * (regression.observations - 1) as f64
            / (regression.observations - regression.predictors - 1) as f64
    } else {
        regression.r_squared
    };
    let inverse = design
        .transpose_owned()
        .map_err(surface_invalid_request)?
        .matmul(&design.as_view())
        .map_err(surface_invalid_request)?
        .pseudoinverse(PseudoinverseOptions::default())
        .map_err(surface_invalid_request)?;
    let standard_errors = (0..regression.predictors)
        .map(|index| {
            let variance =
                inverse.values()[index * regression.predictors + index] * mean_squared_error;
            (variance.is_finite() && variance > 0.0).then(|| variance.sqrt())
        })
        .collect::<Vec<_>>();
    let t_statistics = regression
        .coefficients
        .iter()
        .zip(&standard_errors)
        .map(|(coefficient, standard_error)| {
            standard_error.and_then(|se| (se > 0.0).then_some(coefficient / se))
        })
        .collect::<Vec<_>>();
    Ok(OlsRegressionDiagnosticsF64 {
        regression,
        root_mean_squared_error,
        adjusted_r_squared,
        degrees_of_freedom,
        standard_errors,
        t_statistics,
    })
}

fn validate_ols_inputs(design: &F64Matrix, target: &[f64], tolerance: f64) -> Result<(), String> {
    if target.len() != design.shape().rows {
        return Err("invalid request: OLS target length must match design rows".to_string());
    }
    if target.iter().any(|value| !value.is_finite()) {
        return Err("invalid request: OLS target values must be finite".to_string());
    }
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err("invalid request: OLS tolerance must be finite and non-negative".to_string());
    }
    Ok(())
}

fn ols_from_coefficients(
    design: &F64Matrix,
    target: &[f64],
    coefficients: Vec<f64>,
) -> Result<OlsRegressionF64, String> {
    let fitted = design
        .as_view()
        .matvec(&coefficients)
        .map_err(surface_invalid_request)?;
    let residuals = target
        .iter()
        .zip(&fitted)
        .map(|(actual, fitted)| actual - fitted)
        .collect::<Vec<_>>();
    let mean_target = target.iter().sum::<f64>() / target.len() as f64;
    let ss_res = residuals.iter().map(|value| value * value).sum::<f64>();
    let ss_tot = target
        .iter()
        .map(|value| (value - mean_target).powi(2))
        .sum::<f64>();
    let r_squared = if ss_tot <= f64::EPSILON {
        if ss_res <= f64::EPSILON {
            1.0
        } else {
            0.0
        }
    } else {
        1.0 - ss_res / ss_tot
    };
    Ok(OlsRegressionF64 {
        coefficients,
        fitted,
        residuals,
        r_squared,
        observations: design.shape().rows,
        predictors: design.shape().cols,
    })
}

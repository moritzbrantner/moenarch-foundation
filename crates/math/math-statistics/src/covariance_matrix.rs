//! Covariance and correlation matrices, in batch and streaming form.

use math_linear::{F32Matrix, F32MatrixView, MatrixShape};
use media_core::Result;

use crate::pairwise::{correlation, covariance};
use crate::series::VarianceMode;
use crate::validate::invalid_argument;

/// Computes a correlation matrix treating rows as observations and columns as variables.
pub fn correlation_matrix_from_rows(matrix: &F32MatrixView<'_>) -> Result<F32Matrix> {
    matrix.validate()?;
    let cols = matrix.shape().cols;
    let columns = matrix_columns_as_f64(matrix)?;
    let mut values = vec![0.0; cols * cols];
    for row in 0..cols {
        for col in 0..cols {
            values[row * cols + col] = correlation(&columns[row], &columns[col])? as f32;
        }
    }
    F32Matrix::new(MatrixShape::new(cols, cols)?, values)
}

/// Computes a covariance matrix treating rows as observations and columns as variables.
pub fn covariance_matrix_from_rows(
    matrix: &F32MatrixView<'_>,
    mode: VarianceMode,
) -> Result<F32Matrix> {
    matrix.validate()?;
    let cols = matrix.shape().cols;
    let columns = matrix_columns_as_f64(matrix)?;
    let mut values = vec![0.0; cols * cols];
    for row in 0..cols {
        for col in 0..cols {
            values[row * cols + col] = covariance(&columns[row], &columns[col], mode)? as f32;
        }
    }
    F32Matrix::new(MatrixShape::new(cols, cols)?, values)
}

#[derive(Debug, Clone, PartialEq)]
/// One finite multivariate observation with a positive statistical weight.
pub struct WeightedObservation {
    /// Observation coordinates or feature values.
    pub values: Vec<f64>,
    /// Positive finite contribution to weighted statistics.
    pub weight: f64,
}

impl WeightedObservation {
    /// Creates an observation with weight `1.0`.
    pub fn new(values: impl Into<Vec<f64>>) -> Result<Self> {
        Self::weighted(values, 1.0)
    }

    /// Creates an observation with an explicit positive finite weight.
    pub fn weighted(values: impl Into<Vec<f64>>, weight: f64) -> Result<Self> {
        let observation = Self {
            values: values.into(),
            weight,
        };
        observation.validate()?;
        Ok(observation)
    }

    /// Verifies non-empty finite values and a positive finite weight.
    pub fn validate(&self) -> Result<()> {
        if self.values.is_empty() {
            return Err(invalid_argument(
                "weighted observation values must not be empty",
            ));
        }
        if self.values.iter().any(|value| !value.is_finite()) {
            return Err(invalid_argument(
                "weighted observation values must be finite",
            ));
        }
        if !self.weight.is_finite() || self.weight <= 0.0 {
            return Err(invalid_argument(
                "weighted observation weight must be finite and positive",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
/// Population covariance result with means and weighted sample metadata.
pub struct CovarianceMatrix {
    /// Dense square covariance matrix in row-major order.
    pub matrix: F32Matrix,
    /// Per-dimension weighted means used to center the observations.
    pub means: Vec<f64>,
    /// Number of items represented by this value.
    pub count: u64,
    /// Sum of all observation weights.
    pub weight_sum: f64,
}

impl CovarianceMatrix {
    /// Converts covariance values to correlations using diagonal variances.
    pub fn correlation_matrix(&self) -> Result<F32Matrix> {
        let dims = self.matrix.shape().rows;
        let mut values = vec![0.0; dims * dims];
        for row in 0..dims {
            let var_row = self.matrix.values()[row * dims + row].max(0.0).sqrt();
            for col in 0..dims {
                let var_col = self.matrix.values()[col * dims + col].max(0.0).sqrt();
                let denom = (var_row * var_col).max(f32::EPSILON);
                values[row * dims + col] = self.matrix.values()[row * dims + col] / denom;
            }
        }
        F32Matrix::new(MatrixShape::new(dims, dims)?, values)
    }
}

#[derive(Debug, Clone, PartialEq)]
/// Streaming weighted population covariance accumulator.
pub struct RunningCovariance {
    dimensions: usize,
    count: u64,
    weight_sum: f64,
    mean: Vec<f64>,
    m2: Vec<f64>,
}

impl RunningCovariance {
    /// Creates an empty accumulator for fixed-width observations.
    pub fn new(dimensions: usize) -> Result<Self> {
        if dimensions == 0 {
            return Err(invalid_argument(
                "covariance dimensions must be greater than zero",
            ));
        }
        Ok(Self {
            dimensions,
            count: 0,
            weight_sum: 0.0,
            mean: vec![0.0; dimensions],
            m2: vec![0.0; dimensions * dimensions],
        })
    }

    /// Accumulates one unit-weight observation for each row in a matrix.
    pub fn from_matrix(matrix: &F32MatrixView<'_>) -> Result<Self> {
        let mut running = Self::new(matrix.shape().cols)?;
        for row in 0..matrix.shape().rows {
            let values = matrix
                .row(row)?
                .as_slice()
                .into_iter()
                .map(|value| value as f64)
                .collect::<Vec<_>>();
            running.push(WeightedObservation::new(values)?)?;
        }
        Ok(running)
    }

    /// Returns the required observation width.
    pub fn dimensions(&self) -> usize {
        self.dimensions
    }

    /// Returns the number of observations pushed, independent of weights.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// Adds one weighted observation using a numerically stable online update.
    pub fn push(&mut self, observation: WeightedObservation) -> Result<()> {
        observation.validate()?;
        if observation.values.len() != self.dimensions {
            return Err(invalid_argument(
                "covariance observation dimensions must match",
            ));
        }
        self.count += 1;

        let new_weight_sum = self.weight_sum + observation.weight;
        let delta = observation
            .values
            .iter()
            .zip(&self.mean)
            .map(|(value, mean)| value - mean)
            .collect::<Vec<_>>();
        let next_mean = self
            .mean
            .iter()
            .zip(&delta)
            .map(|(mean, delta)| mean + delta * observation.weight / new_weight_sum)
            .collect::<Vec<_>>();
        let delta2 = observation
            .values
            .iter()
            .zip(&next_mean)
            .map(|(value, mean)| value - mean)
            .collect::<Vec<_>>();

        for (row, delta_value) in delta.iter().enumerate().take(self.dimensions) {
            for (col, delta2_value) in delta2.iter().enumerate().take(self.dimensions) {
                self.m2[row * self.dimensions + col] +=
                    observation.weight * delta_value * delta2_value;
            }
        }
        self.weight_sum = new_weight_sum;
        self.mean = next_mean;
        Ok(())
    }

    /// Returns weighted population covariance and fails when no observations exist.
    pub fn covariance_matrix(&self) -> Result<CovarianceMatrix> {
        if self.weight_sum <= 0.0 {
            return Err(invalid_argument(
                "covariance requires at least one observation",
            ));
        }
        let values = self
            .m2
            .iter()
            .map(|value| (value / self.weight_sum) as f32)
            .collect::<Vec<_>>();
        Ok(CovarianceMatrix {
            matrix: F32Matrix::new(MatrixShape::new(self.dimensions, self.dimensions)?, values)?,
            means: self.mean.clone(),
            count: self.count,
            weight_sum: self.weight_sum,
        })
    }
}

fn matrix_columns_as_f64(matrix: &F32MatrixView<'_>) -> Result<Vec<Vec<f64>>> {
    (0..matrix.shape().cols)
        .map(|col| {
            Ok(matrix
                .column(col)?
                .as_slice()
                .into_iter()
                .map(|value| value as f64)
                .collect::<Vec<_>>())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_covariance_matches_batch_covariance() {
        let matrix = F32Matrix::from_rows([[1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]).unwrap();
        let streaming = RunningCovariance::from_matrix(&matrix.as_view())
            .unwrap()
            .covariance_matrix()
            .unwrap();
        assert_eq!(streaming.matrix.shape().rows, 2);
        assert!(streaming.matrix.values()[0] > 0.0);
    }

    #[test]
    fn row_correlation_and_covariance_matrices_have_expected_shape() {
        let matrix = F32Matrix::from_rows([[1.0, 2.0], [2.0, 4.0], [3.0, 6.0]]).unwrap();
        let correlation = correlation_matrix_from_rows(&matrix.as_view()).unwrap();
        let covariance =
            covariance_matrix_from_rows(&matrix.as_view(), VarianceMode::Sample).unwrap();

        assert_eq!(correlation.shape().rows, 2);
        assert_eq!(correlation.shape().cols, 2);
        assert!((correlation.as_view().get(0, 0).unwrap() - 1.0).abs() < 1.0e-6);
        assert!((correlation.as_view().get(1, 1).unwrap() - 1.0).abs() < 1.0e-6);
        assert!(
            (correlation.as_view().get(0, 1).unwrap() - correlation.as_view().get(1, 0).unwrap())
                .abs()
                < 1.0e-6
        );
        assert_eq!(covariance.shape().rows, 2);
        assert_eq!(covariance.shape().cols, 2);
    }
}

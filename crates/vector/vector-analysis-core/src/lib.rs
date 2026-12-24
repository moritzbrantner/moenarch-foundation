#![doc = include_str!("../README.md")]

pub mod surface;
use media_core::{DetectError, Result};
use numbers_core::is_finite_f32_slice;

#[derive(Debug, Clone, PartialEq)]
/// Owned finite `f32` vector used by vector metrics and matrix bridges.
pub struct DenseVector {
    values: Vec<f32>,
}

impl DenseVector {
    /// Creates a non-empty vector and rejects non-finite components.
    pub fn new(values: impl Into<Vec<f32>>) -> Result<Self> {
        let vector = Self {
            values: values.into(),
        };
        vector.validate()?;
        Ok(vector)
    }

    /// Borrows the vector components in storage order.
    pub fn as_slice(&self) -> &[f32] {
        &self.values
    }

    /// Consumes the vector and returns its components.
    pub fn into_values(self) -> Vec<f32> {
        self.values
    }

    /// Returns the component count.
    pub fn dimensions(&self) -> usize {
        self.values.len()
    }

    /// Verifies that the vector is non-empty and all components are finite.
    pub fn validate(&self) -> Result<()> {
        if self.values.is_empty() {
            return Err(invalid_argument("vector must not be empty"));
        }
        if !is_finite_f32_slice(&self.values) {
            return Err(invalid_argument("vector components must be finite"));
        }
        Ok(())
    }

    /// Returns a unit-length copy or fails for the zero vector.
    pub fn l2_normalized(&self) -> Result<Self> {
        self.normalized_with_norm().map(|(unit, _)| unit)
    }

    fn normalized_with_norm(&self) -> Result<(Self, f64)> {
        let norm = norm_wide(self.as_slice());
        if norm == 0.0 {
            return Err(invalid_argument("vector norm must be greater than zero"));
        }
        let values = self
            .values
            .iter()
            .map(|&x| (f64::from(x) / norm) as f32)
            .collect();
        Ok((Self { values }, norm))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Distance or similarity metric selectable through [`metric_distance`].
pub enum VectorMetric {
    /// Cosine distance, computed as `1.0 - cosine_similarity`.
    Cosine,
    /// Euclidean L2 distance.
    Euclidean,
    /// Manhattan L1 distance.
    Manhattan,
    /// Negative dot product, useful when smaller metric values rank higher.
    Dot,
}

#[derive(Debug, Clone, PartialEq)]
/// Per-dimension summary for a batch of same-length dense vectors.
pub struct VectorStats {
    /// Number of components in every vector in the batch.
    pub dimensions: usize,
    /// Per-dimension arithmetic mean.
    pub mean: Vec<f32>,
    /// Per-dimension minimum.
    pub min: Vec<f32>,
    /// Per-dimension maximum.
    pub max: Vec<f32>,
}

// Even the square of the smallest f32 subnormal and the sum of a
// slice of squared f32::MAX values fit in the exponent range of f64.
fn norm_wide(values: &[f32]) -> f64 {
    values
        .iter()
        .map(|&x| f64::from(x).powi(2))
        .sum::<f64>()
        .sqrt()
}

fn finite_scalar(value: f64) -> Result<f32> {
    let result = value as f32;
    if result.is_finite() {
        Ok(result)
    } else {
        Err(invalid_argument(
            "metric result exceeds the finite f32 range",
        ))
    }
}

/// Computes the dot product for two finite vectors with identical dimensions.
pub fn dot(left: &[f32], right: &[f32]) -> Result<f32> {
    let value = left
        .iter()
        .zip(right)
        .map(|(&x, &y)| f64::from(x) * f64::from(y))
        .sum();
    validate_pair_reduction(left, right, value)?;
    finite_scalar(value)
}

/// Computes the Euclidean norm for a non-empty finite vector.
pub fn l2_norm(values: &[f32]) -> Result<f32> {
    validate_slice(values, "vector")?;
    finite_scalar(norm_wide(values))
}

/// Turns classification logits into probabilities that sum to one.
///
/// The largest logit is subtracted first, so large logits do not overflow.
/// Unlike the metrics in this crate, this does not reject its input: empty
/// logits give an empty result, and logits that cannot be normalized (any NaN or
/// positive infinity, or nothing but negative infinity) give all zeros.
pub fn softmax(logits: &[f32]) -> Vec<f32> {
    if logits.is_empty() {
        return Vec::new();
    }
    let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut probabilities = logits
        .iter()
        .map(|value| (value - max).exp())
        .collect::<Vec<_>>();
    let total = probabilities.iter().sum::<f32>();
    if total <= f32::EPSILON || !total.is_finite() {
        return vec![0.0; logits.len()];
    }
    for probability in &mut probabilities {
        *probability /= total;
    }
    probabilities
}

/// Computes cosine similarity in [-1, 1] and rejects zero-norm inputs.
pub fn cosine_similarity(left: &[f32], right: &[f32]) -> Result<f32> {
    let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
    for (&x, &y) in left.iter().zip(right) {
        let (x, y) = (f64::from(x), f64::from(y));
        xy += x * y;
        xx += x * x;
        yy += y * y;
    }
    validate_pair_reduction(left, right, xy)?;
    if xx == 0.0 || yy == 0.0 {
        return Err(invalid_argument(
            "cosine similarity requires non-zero vectors",
        ));
    }
    Ok((xy / (xx * yy).sqrt()).clamp(-1.0, 1.0) as f32)
}

/// Computes Euclidean distance for two finite vectors with identical dimensions.
pub fn euclidean_distance(left: &[f32], right: &[f32]) -> Result<f32> {
    let value = left
        .iter()
        .zip(right)
        .map(|(&x, &y)| (f64::from(x) - f64::from(y)).powi(2))
        .sum::<f64>()
        .sqrt();
    validate_pair_reduction(left, right, value)?;
    finite_scalar(value)
}

/// Computes Manhattan distance for two finite vectors with identical dimensions.
pub fn manhattan_distance(left: &[f32], right: &[f32]) -> Result<f32> {
    let value = left
        .iter()
        .zip(right)
        .map(|(&x, &y)| (f64::from(x) - f64::from(y)).abs())
        .sum();
    validate_pair_reduction(left, right, value)?;
    finite_scalar(value)
}

fn column_means(
    vectors: &[DenseVector],
    dimensions: usize,
    mut observe: impl FnMut(usize, f32),
) -> Vec<f32> {
    let mut sums = vec![0.0_f64; dimensions];
    for vector in vectors {
        for (index, (sum, &value)) in sums.iter_mut().zip(vector.as_slice()).enumerate() {
            *sum += f64::from(value);
            observe(index, value);
        }
    }
    sums.into_iter()
        .map(|sum| (sum / vectors.len() as f64) as f32)
        .collect()
}

/// Computes the per-dimension arithmetic mean of a non-empty vector batch.
pub fn mean_vector(vectors: &[DenseVector]) -> Result<DenseVector> {
    let dimensions = validate_vector_set(vectors)?;
    DenseVector::new(column_means(vectors, dimensions, |_, _| {}))
}

/// Computes per-dimension mean, minimum, and maximum for a vector batch.
pub fn vector_stats(vectors: &[DenseVector]) -> Result<VectorStats> {
    let dimensions = validate_vector_set(vectors)?;
    let mut min = vectors[0].as_slice().to_vec();
    let mut max = vectors[0].as_slice().to_vec();
    let mean = column_means(vectors, dimensions, |index, value| {
        min[index] = min[index].min(value);
        max[index] = max[index].max(value);
    });
    Ok(VectorStats {
        dimensions,
        mean,
        min,
        max,
    })
}

/// Applies the selected metric to two finite vectors with identical dimensions.
pub fn metric_distance(metric: VectorMetric, left: &[f32], right: &[f32]) -> Result<f32> {
    match metric {
        VectorMetric::Cosine => Ok(1.0 - cosine_similarity(left, right)?),
        VectorMetric::Euclidean => euclidean_distance(left, right),
        VectorMetric::Manhattan => manhattan_distance(left, right),
        VectorMetric::Dot => Ok(-dot(left, right)?),
    }
}

fn validate_vector_set(vectors: &[DenseVector]) -> Result<usize> {
    if vectors.is_empty() {
        return Err(invalid_argument("vector set must not be empty"));
    }
    let dimensions = vectors[0].dimensions();
    for vector in vectors {
        if vector.dimensions() != dimensions {
            return Err(invalid_argument(
                "all vectors must have the same dimensions",
            ));
        }
    }
    Ok(dimensions)
}

// Every component participates in a product or difference. A non-finite
// operand propagates through the sum (even infinity times zero gives NaN).
// Check the wide result before clamping or narrowing. Only rescan on error
// to preserve the original left/right diagnostics, including unmatched tails.
fn validate_pair_reduction(left: &[f32], right: &[f32], value: f64) -> Result<()> {
    if !left.is_empty() && left.len() == right.len() && value.is_finite() {
        return Ok(());
    }
    validate_slice(left, "left vector")?;
    validate_slice(right, "right vector")?;
    if left.len() != right.len() {
        return Err(invalid_argument("vectors must have the same dimensions"));
    }
    Ok(())
}

fn validate_slice(values: &[f32], name: &str) -> Result<()> {
    if values.is_empty() {
        return Err(invalid_argument(format!("{name} must not be empty")));
    }
    if !is_finite_f32_slice(values) {
        return Err(invalid_argument(format!(
            "{name} components must be finite"
        )));
    }
    Ok(())
}

fn invalid_argument(message: impl Into<String>) -> DetectError {
    DetectError::InvalidArgument(message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn softmax_normalizes_logits_in_input_order() {
        let scores = softmax(&[1.0, 3.0, 2.0]);
        assert!((scores.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert!(scores[1] > scores[2] && scores[2] > scores[0]);

        assert_eq!(softmax(&[7.0]), [1.0]);
        assert_eq!(softmax(&[1.0e30, 1.0e30]), [0.5, 0.5]);
        assert_eq!(softmax(&[0.0, f32::NEG_INFINITY]), [1.0, 0.0]);
    }

    #[test]
    fn softmax_reports_unusable_logits_as_zeros() {
        assert!(softmax(&[]).is_empty());
        assert_eq!(softmax(&[1.0, f32::NAN]), [0.0, 0.0]);
        assert_eq!(softmax(&[1.0, f32::INFINITY]), [0.0, 0.0]);
        assert_eq!(softmax(&[f32::NEG_INFINITY; 2]), [0.0, 0.0]);
    }

    #[test]
    fn computes_cosine_similarity() {
        let similarity = cosine_similarity(&[1.0, 0.0], &[0.0, 1.0]).unwrap();
        assert_eq!(similarity, 0.0);
    }

    #[test]
    fn euclidean_and_manhattan_distances_are_symmetric() {
        let left = [1.0, -2.0, 3.0];
        let right = [4.0, 0.5, -1.0];

        assert_eq!(
            euclidean_distance(&left, &right).unwrap(),
            euclidean_distance(&right, &left).unwrap()
        );
        assert_eq!(
            manhattan_distance(&left, &right).unwrap(),
            manhattan_distance(&right, &left).unwrap()
        );
    }

    #[test]
    fn cosine_metric_matches_similarity_relationship() {
        let left = [1.0, 1.0];
        let right = [1.0, 0.0];
        let similarity = cosine_similarity(&left, &right).unwrap();
        let distance = metric_distance(VectorMetric::Cosine, &left, &right).unwrap();

        assert!((distance - (1.0 - similarity)).abs() < 1.0e-6);
    }

    #[test]
    fn zero_vectors_fail_normalization_and_cosine() {
        let zero = DenseVector::new([0.0, 0.0]).unwrap();

        assert!(zero.l2_normalized().is_err());
        assert!(cosine_similarity(zero.as_slice(), &[1.0, 0.0]).is_err());
    }

    #[test]
    fn computes_mean_vector() {
        let mean = mean_vector(&[
            DenseVector::new([1.0, 3.0]).unwrap(),
            DenseVector::new([3.0, 5.0]).unwrap(),
        ])
        .unwrap();
        assert_eq!(mean.as_slice(), &[2.0, 4.0]);
    }
}

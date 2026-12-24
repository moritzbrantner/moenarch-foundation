//! Covariance, correlation, and rank statistics of two series.

use media_core::Result;

use crate::series::{mean, std_dev, variance_denominator, VarianceMode};
use crate::validate::{invalid_argument, validate_pair, validate_series, validate_window};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Method used to assign ranks to tied values.
pub enum RankMethod {
    /// Tied values receive the average of their one-based rank positions.
    Average,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Pairwise summary for two equally sized finite scalar series.
pub struct PairwiseSummary {
    /// Arithmetic mean of the left series.
    pub left_mean: f64,
    /// Arithmetic mean of the right series.
    pub right_mean: f64,
    /// Covariance using the requested normalization.
    pub covariance: f64,
    /// Pearson correlation.
    pub correlation: f64,
    /// Number of paired observations.
    pub observations: usize,
}

/// Returns covariance between two equally sized finite scalar series.
pub fn covariance(left: &[f64], right: &[f64], mode: VarianceMode) -> Result<f64> {
    validate_pair(left, right)?;
    let denom = variance_denominator(left.len(), mode)?;
    let left_mean = mean(left)?;
    let right_mean = mean(right)?;
    Ok(left
        .iter()
        .zip(right)
        .map(|(left, right)| (left - left_mean) * (right - right_mean))
        .sum::<f64>()
        / denom)
}

/// Returns Pearson correlation between two equally sized finite scalar series.
pub fn correlation(left: &[f64], right: &[f64]) -> Result<f64> {
    let cov = covariance(left, right, VarianceMode::Sample)?;
    let left_std = std_dev(left, VarianceMode::Sample)?;
    let right_std = std_dev(right, VarianceMode::Sample)?;
    let denom = left_std * right_std;
    if denom <= f64::EPSILON {
        return Err(invalid_argument("correlation requires non-zero variance"));
    }
    Ok((cov / denom).clamp(-1.0, 1.0))
}

/// Returns pairwise mean, covariance, and correlation for two scalar series.
pub fn summarize_pair(left: &[f64], right: &[f64], mode: VarianceMode) -> Result<PairwiseSummary> {
    validate_pair(left, right)?;
    Ok(PairwiseSummary {
        left_mean: mean(left)?,
        right_mean: mean(right)?,
        covariance: covariance(left, right, mode)?,
        correlation: correlation(left, right)?,
        observations: left.len(),
    })
}

/// Returns rolling correlations for fixed-size paired windows.
pub fn rolling_correlation(left: &[f64], right: &[f64], window: usize) -> Result<Vec<f64>> {
    validate_pair(left, right)?;
    validate_window(window, left.len())?;
    let mut values = Vec::with_capacity(left.len() + 1 - window);
    for start in 0..=(left.len() - window) {
        values.push(correlation(
            &left[start..start + window],
            &right[start..start + window],
        )?);
    }
    Ok(values)
}

/// Returns one-based average ranks for finite scalar values.
pub fn rank_values(values: &[f64]) -> Result<Vec<f64>> {
    validate_series(values, "series")?;
    let mut indexed = values
        .iter()
        .copied()
        .enumerate()
        .collect::<Vec<(usize, f64)>>();
    indexed.sort_by(|left, right| {
        left.1
            .partial_cmp(&right.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.0.cmp(&right.0))
    });
    let mut ranks = vec![0.0; values.len()];
    let mut start = 0;
    while start < indexed.len() {
        let mut end = start + 1;
        while end < indexed.len() && indexed[end].1 == indexed[start].1 {
            end += 1;
        }
        let average_rank = (start + 1 + end) as f64 / 2.0;
        for index in start..end {
            ranks[indexed[index].0] = average_rank;
        }
        start = end;
    }
    Ok(ranks)
}

/// Computes Spearman rank correlation using average ranks for ties.
pub fn spearman_correlation(left: &[f64], right: &[f64]) -> Result<f64> {
    validate_pair(left, right)?;
    correlation(&rank_values(left)?, &rank_values(right)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::assert_close;

    #[test]
    fn ranks_and_spearman_handle_ties() {
        assert_eq!(
            rank_values(&[3.0, 1.0, 1.0, 2.0]).unwrap(),
            vec![4.0, 1.5, 1.5, 3.0]
        );
        assert_close(
            spearman_correlation(&[1.0, 2.0, 3.0], &[2.0, 4.0, 6.0]).unwrap(),
            1.0,
        );
    }
}

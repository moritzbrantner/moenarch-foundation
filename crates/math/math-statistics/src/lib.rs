#![doc = include_str!("../README.md")]

mod covariance_matrix;
mod normalizer;
mod pairwise;
mod pca;
mod regression;
mod series;
pub mod surface;
#[cfg(test)]
mod test_support;
pub mod time_series;
mod validate;

pub use covariance_matrix::{
    correlation_matrix_from_rows, covariance_matrix_from_rows, CovarianceMatrix, RunningCovariance,
    WeightedObservation,
};
pub use normalizer::{MinMaxNormalizer, ZScoreNormalizer};
pub use pairwise::{
    correlation, covariance, rank_values, rolling_correlation, spearman_correlation,
    summarize_pair, PairwiseSummary, RankMethod,
};
pub use pca::PrincipalComponents;
pub use regression::{
    ordinary_least_squares, ordinary_least_squares_diagnostics, ridge_regression,
    simple_linear_regression, LinearRegressionSummary, OlsRegression, OlsRegressionDiagnostics,
    RidgeRegression,
};
pub use series::{
    changes, cumulative_compounded_return, max_drawdown, mean, rolling_mean, rolling_min_max,
    rolling_std_dev, std_dev, summarize_series, tail_risk, variance, z_scores, ChangeMethod,
    Drawdown, SeriesSummary, TailRisk, VarianceMode,
};
pub use time_series::{
    autocorrelation, autocorrelation_series, autocovariance, autocovariance_series,
    cross_correlation, cross_correlation_series, cross_covariance, cross_covariance_series,
};

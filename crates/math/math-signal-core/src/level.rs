//! Signal levels, peak normalization, and decibel conversion.

use media_core::Result;

use crate::validate::{invalid_argument, validate_samples};

#[derive(Debug, Clone, Copy, PartialEq)]
/// Basic finite mono signal level summary.
pub struct SignalLevels {
    /// Number of samples summarized.
    pub count: usize,
    /// Maximum absolute sample value.
    pub peak: f32,
    /// Root mean square amplitude.
    pub rms: f32,
    /// Arithmetic mean sample value.
    pub mean: f32,
    /// Alias for mean, named for audio DC offset workflows.
    pub dc_offset: f32,
}

/// Computes peak, RMS, mean, and DC offset for a finite mono signal.
pub fn signal_levels(samples: &[f32]) -> Result<SignalLevels> {
    validate_samples(samples, "samples")?;
    if samples.is_empty() {
        return Err(invalid_argument("samples must not be empty"));
    }
    let count = samples.len();
    let peak = samples
        .iter()
        .map(|sample| sample.abs())
        .fold(0.0, f32::max);
    // A running f32 sum stops registering samples after a few minutes of audio.
    let sum = samples.iter().copied().map(f64::from).sum::<f64>();
    let square_sum = samples
        .iter()
        .map(|&sample| f64::from(sample) * f64::from(sample))
        .sum::<f64>();
    let mean = (sum / count as f64) as f32;
    let rms = (square_sum / count as f64).sqrt() as f32;
    Ok(SignalLevels {
        count,
        peak,
        rms,
        mean,
        dc_offset: mean,
    })
}

/// Scales a finite mono signal to a target peak amplitude.
pub fn normalize_peak(samples: &[f32], target_peak: f32) -> Result<Vec<f32>> {
    validate_samples(samples, "samples")?;
    if !target_peak.is_finite() || target_peak < 0.0 {
        return Err(invalid_argument(
            "target peak must be finite and non-negative",
        ));
    }
    if samples.is_empty() {
        return Ok(Vec::new());
    }
    let peak = signal_levels(samples)?.peak;
    if peak <= f32::EPSILON {
        if target_peak == 0.0 {
            return Ok(samples.to_vec());
        }
        return Err(invalid_argument(
            "cannot normalize a silent signal to a non-zero peak",
        ));
    }
    let scale = target_peak / peak;
    samples
        .iter()
        .map(|sample| {
            let value = sample * scale;
            if value.is_finite() {
                Ok(value)
            } else {
                Err(invalid_argument(
                    "peak normalization produced non-finite values",
                ))
            }
        })
        .collect()
}

/// Converts decibels to a linear amplitude ratio.
pub fn db_to_linear(db: f32) -> Result<f32> {
    if !db.is_finite() {
        return Err(invalid_argument("dB value must be finite"));
    }
    Ok(10.0_f32.powf(db / 20.0))
}

/// Converts a linear amplitude ratio to decibels.
pub fn linear_to_db(linear: f32) -> Result<f32> {
    if !linear.is_finite() || linear <= 0.0 {
        return Err(invalid_argument(
            "linear amplitude must be finite and greater than zero",
        ));
    }
    Ok(20.0 * linear.log10())
}

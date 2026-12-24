//! Sample rates, interpolation, and resampling.

use media_core::{DetectError, Result};

use crate::validate::{invalid_argument, validate_samples};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
/// Data type for sample rate.
pub struct SampleRate(pub u32);

impl SampleRate {
    /// Creates a new value.
    pub fn new(value: u32) -> Result<Self> {
        if value == 0 {
            return Err(DetectError::InvalidAudioFormat {
                sample_rate: value,
                channels: 1,
            });
        }
        Ok(Self(value))
    }

    /// Returns get.
    pub fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Data type for resample ratio.
pub struct ResampleRatio {
    /// The input value.
    pub input: SampleRate,
    /// The output value.
    pub output: SampleRate,
}

impl ResampleRatio {
    /// Creates a new value.
    pub fn new(input: SampleRate, output: SampleRate) -> Result<Self> {
        let ratio = Self { input, output };
        ratio.validate()?;
        Ok(ratio)
    }

    /// Validates this value.
    pub fn validate(self) -> Result<()> {
        SampleRate::new(self.input.get())?;
        SampleRate::new(self.output.get())?;
        Ok(())
    }

    /// Borrows this value as a f64.
    pub fn as_f64(self) -> f64 {
        self.output.get() as f64 / self.input.get() as f64
    }

    /// Returns source position for output.
    pub fn source_position_for_output(self, output_index: usize) -> f64 {
        output_index as f64 * self.input.get() as f64 / self.output.get() as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Variants describing interpolation mode.
pub enum InterpolationMode {
    /// The nearest variant.
    Nearest,
    /// The linear variant.
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Data type for resample spec.
pub struct ResampleSpec {
    /// The input value.
    pub input: SampleRate,
    /// The output value.
    pub output: SampleRate,
    /// The interpolation value.
    pub interpolation: InterpolationMode,
}

impl ResampleSpec {
    /// Creates a new value.
    pub fn new(
        input: SampleRate,
        output: SampleRate,
        interpolation: InterpolationMode,
    ) -> Result<Self> {
        let spec = Self {
            input,
            output,
            interpolation,
        };
        spec.validate()?;
        Ok(spec)
    }

    /// Validates this value.
    pub fn validate(self) -> Result<()> {
        ResampleRatio::new(self.input, self.output)?;
        Ok(())
    }

    /// Returns ratio.
    pub fn ratio(self) -> ResampleRatio {
        ResampleRatio {
            input: self.input,
            output: self.output,
        }
    }
}

/// Returns interpolate at.
pub fn interpolate_at(samples: &[f32], position: f64, mode: InterpolationMode) -> Result<f32> {
    if samples.is_empty() {
        return Err(invalid_argument("samples must not be empty"));
    }
    if !position.is_finite() || position < 0.0 {
        return Err(invalid_argument(
            "interpolation position must be finite and non-negative",
        ));
    }
    let max_index = samples.len().saturating_sub(1) as f64;
    let clamped = position.min(max_index);
    Ok(match mode {
        InterpolationMode::Nearest => samples[clamped.round() as usize],
        InterpolationMode::Linear => {
            let left = clamped.floor() as usize;
            let right = clamped.ceil() as usize;
            if left == right {
                samples[left]
            } else {
                let fraction = (clamped - left as f64) as f32;
                samples[left] * (1.0 - fraction) + samples[right] * fraction
            }
        }
    })
}

/// Resamples a mono buffer with the requested interpolation mode.
pub fn resample_mono(
    samples: &[f32],
    input_rate: SampleRate,
    output_rate: SampleRate,
    mode: InterpolationMode,
) -> Result<Vec<f32>> {
    ResampleRatio::new(input_rate, output_rate)?;
    if samples.is_empty() {
        return Ok(Vec::new());
    }
    if samples.iter().any(|sample| !sample.is_finite()) {
        return Err(invalid_argument("samples must be finite"));
    }
    if input_rate == output_rate {
        return Ok(samples.to_vec());
    }
    let ratio = output_rate.get() as f64 / input_rate.get() as f64;
    let output_len = ((samples.len() as f64) * ratio).round().max(1.0) as usize;
    let spec = ResampleSpec::new(input_rate, output_rate, mode)?;
    (0..output_len)
        .map(|index| {
            interpolate_at(
                samples,
                spec.ratio().source_position_for_output(index),
                mode,
            )
        })
        .collect()
}

/// Resamples interleaved audio with independent per-channel interpolation.
pub fn resample_interleaved(
    samples: &[f32],
    channels: u16,
    input_rate: SampleRate,
    output_rate: SampleRate,
    mode: InterpolationMode,
) -> Result<Vec<f32>> {
    if channels == 0 {
        return Err(DetectError::InvalidAudioFormat {
            sample_rate: input_rate.get(),
            channels,
        });
    }
    ResampleRatio::new(input_rate, output_rate)?;
    if !samples.len().is_multiple_of(channels as usize) {
        return Err(invalid_argument(
            "interleaved sample length must be divisible by channel count",
        ));
    }
    if samples.is_empty() {
        return Ok(Vec::new());
    }
    validate_samples(samples, "samples")?;
    if input_rate == output_rate {
        return Ok(samples.to_vec());
    }
    let channels_usize = channels as usize;
    let frames = samples.len() / channels_usize;
    let ratio = output_rate.get() as f64 / input_rate.get() as f64;
    let output_frames = ((frames as f64) * ratio).round().max(1.0) as usize;
    let spec = ResampleSpec::new(input_rate, output_rate, mode)?;
    let mut output = Vec::with_capacity(output_frames * channels_usize);
    let frame = |index: usize| &samples[index * channels_usize..][..channels_usize];
    let last_frame = (frames - 1) as f64;
    for output_frame in 0..output_frames {
        // All channels of a frame share one source position. It is finite and
        // non-negative because both rates are positive.
        let position = spec
            .ratio()
            .source_position_for_output(output_frame)
            .min(last_frame);
        match mode {
            InterpolationMode::Nearest => {
                output.extend_from_slice(frame(position.round() as usize));
            }
            InterpolationMode::Linear => {
                let left = position as usize;
                let offset = position - left as f64;
                if offset == 0.0 {
                    output.extend_from_slice(frame(left));
                } else {
                    let fraction = offset as f32;
                    output.extend(
                        frame(left)
                            .iter()
                            .zip(frame(left + 1))
                            .map(|(left, right)| left * (1.0 - fraction) + right * fraction),
                    );
                }
            }
        }
    }
    Ok(output)
}

/// Returns resample indices.
pub fn resample_indices(spec: ResampleSpec, output_len: usize) -> Result<Vec<f64>> {
    spec.validate()?;
    Ok((0..output_len)
        .map(|index| spec.ratio().source_position_for_output(index))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{db_to_linear, linear_to_db};

    #[test]
    fn interpolation_handles_edge_cases() {
        assert_eq!(
            interpolate_at(&[0.0, 10.0], 0.5, InterpolationMode::Linear).unwrap(),
            5.0
        );
        assert_eq!(
            interpolate_at(&[0.0, 10.0], 2.0, InterpolationMode::Nearest).unwrap(),
            10.0
        );
    }

    #[test]
    fn resampling_and_db_helpers_work() {
        let input = SampleRate::new(4).unwrap();
        let output = SampleRate::new(8).unwrap();
        let resampled =
            resample_mono(&[0.0, 1.0, 0.0], input, output, InterpolationMode::Linear).unwrap();
        assert_eq!(resampled.len(), 6);
        assert_eq!(resampled[0], 0.0);
        assert_eq!(*resampled.last().unwrap(), 0.0);

        let interleaved = resample_interleaved(
            &[0.0, 1.0, 1.0, 0.0],
            2,
            SampleRate::new(2).unwrap(),
            SampleRate::new(4).unwrap(),
            InterpolationMode::Linear,
        )
        .unwrap();
        assert_eq!(interleaved.len(), 8);
        assert!((db_to_linear(6.020_600_3).unwrap() - 2.0).abs() < 1.0e-5);
        assert!(linear_to_db(2.0).unwrap() > 6.0);
    }

    #[test]
    fn interleaved_resampling_rejects_non_finite_samples() {
        let rate = SampleRate::new(48_000).unwrap();
        assert!(
            resample_interleaved(&[f32::NAN, 0.0], 2, rate, rate, InterpolationMode::Linear,)
                .is_err()
        );
        assert!(resample_interleaved(
            &[0.0, f32::INFINITY],
            2,
            rate,
            SampleRate::new(96_000).unwrap(),
            InterpolationMode::Linear,
        )
        .is_err());
    }

    #[test]
    fn interleaved_resampling_validates_rates_before_fast_paths() {
        assert!(resample_interleaved(
            &[0.0, 0.0],
            2,
            SampleRate(0),
            SampleRate(0),
            InterpolationMode::Linear,
        )
        .is_err());
        assert!(resample_interleaved(
            &[],
            2,
            SampleRate(0),
            SampleRate(48_000),
            InterpolationMode::Linear,
        )
        .is_err());
    }
}

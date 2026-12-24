//! Biquad designs and FIR filters.

use media_core::Result;

use crate::resample::SampleRate;
use crate::validate::{invalid_argument, validate_samples};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Variants describing biquad design.
pub enum BiquadDesign {
    /// The low pass variant.
    LowPass,
    /// The high pass variant.
    HighPass,
    /// The band pass variant.
    BandPass,
    /// The notch variant.
    Notch,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Variants describing parametric biquad design.
pub enum ParametricBiquadDesign {
    /// The low pass variant.
    LowPass,
    /// The high pass variant.
    HighPass,
    /// The band pass variant.
    BandPass,
    /// The notch variant.
    Notch,
    /// Peaking equalizer with gain in dB.
    PeakingEq { gain_db: f32 },
    /// Low shelf with gain in dB.
    LowShelf { gain_db: f32 },
    /// High shelf with gain in dB.
    HighShelf { gain_db: f32 },
    /// The all pass variant.
    AllPass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Data type for biquad coefficients.
pub struct BiquadCoefficients {
    /// The b0 value.
    pub b0: f32,
    /// The b1 value.
    pub b1: f32,
    /// The b2 value.
    pub b2: f32,
    /// The a1 value.
    pub a1: f32,
    /// The a2 value.
    pub a2: f32,
}

impl BiquadCoefficients {
    /// Validates this value.
    pub fn validate(self) -> Result<()> {
        if [self.b0, self.b1, self.b2, self.a1, self.a2]
            .iter()
            .any(|value| !value.is_finite())
        {
            return Err(invalid_argument("biquad coefficients must be finite"));
        }
        Ok(())
    }
}

impl BiquadDesign {
    /// Returns design.
    pub fn design(
        self,
        sample_rate: SampleRate,
        cutoff_hz: f32,
        q: f32,
    ) -> Result<BiquadCoefficients> {
        if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || !q.is_finite() || q <= 0.0 {
            return Err(invalid_argument(
                "biquad cutoff must be finite and positive, and q must be finite and positive",
            ));
        }
        let nyquist = sample_rate.get() as f32 / 2.0;
        if cutoff_hz >= nyquist {
            return Err(invalid_argument("biquad cutoff must be below Nyquist"));
        }
        let omega = 2.0 * std::f32::consts::PI * cutoff_hz / sample_rate.get() as f32;
        let cos = omega.cos();
        let sin = omega.sin();
        let alpha = sin / (2.0 * q);

        let (b0, b1, b2, a0, a1, a2) = match self {
            Self::LowPass => (
                (1.0 - cos) / 2.0,
                1.0 - cos,
                (1.0 - cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            Self::HighPass => (
                (1.0 + cos) / 2.0,
                -(1.0 + cos),
                (1.0 + cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            Self::BandPass => (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos, 1.0 - alpha),
            Self::Notch => (1.0, -2.0 * cos, 1.0, 1.0 + alpha, -2.0 * cos, 1.0 - alpha),
        };
        BiquadCoefficients {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
        .validate()?;
        Ok(BiquadCoefficients {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        })
    }
}

/// Designs a parametric biquad filter.
pub fn design_parametric_biquad(
    design: ParametricBiquadDesign,
    sample_rate: SampleRate,
    frequency_hz: f32,
    q: f32,
) -> Result<BiquadCoefficients> {
    if !frequency_hz.is_finite() || frequency_hz <= 0.0 || !q.is_finite() || q <= 0.0 {
        return Err(invalid_argument(
            "biquad frequency must be finite and positive, and q must be finite and positive",
        ));
    }
    let nyquist = sample_rate.get() as f32 / 2.0;
    if frequency_hz >= nyquist {
        return Err(invalid_argument("biquad frequency must be below Nyquist"));
    }
    match design {
        ParametricBiquadDesign::LowPass => {
            return BiquadDesign::LowPass.design(sample_rate, frequency_hz, q);
        }
        ParametricBiquadDesign::HighPass => {
            return BiquadDesign::HighPass.design(sample_rate, frequency_hz, q);
        }
        ParametricBiquadDesign::BandPass => {
            return BiquadDesign::BandPass.design(sample_rate, frequency_hz, q);
        }
        ParametricBiquadDesign::Notch => {
            return BiquadDesign::Notch.design(sample_rate, frequency_hz, q);
        }
        _ => {}
    }

    let omega = 2.0 * std::f32::consts::PI * frequency_hz / sample_rate.get() as f32;
    let cos = omega.cos();
    let sin = omega.sin();
    let alpha = sin / (2.0 * q);
    let (b0, b1, b2, a0, a1, a2) = match design {
        ParametricBiquadDesign::PeakingEq { gain_db } => {
            let a = 10.0_f32.powf(gain_db / 40.0);
            (
                1.0 + alpha * a,
                -2.0 * cos,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos,
                1.0 - alpha / a,
            )
        }
        ParametricBiquadDesign::LowShelf { gain_db } => {
            let a = 10.0_f32.powf(gain_db / 40.0);
            let sqrt_a = a.sqrt();
            let shelf_alpha = sin / 2.0 * ((a + 1.0 / a) * (1.0 / q - 1.0) + 2.0).sqrt();
            (
                a * ((a + 1.0) - (a - 1.0) * cos + 2.0 * sqrt_a * shelf_alpha),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                a * ((a + 1.0) - (a - 1.0) * cos - 2.0 * sqrt_a * shelf_alpha),
                (a + 1.0) + (a - 1.0) * cos + 2.0 * sqrt_a * shelf_alpha,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                (a + 1.0) + (a - 1.0) * cos - 2.0 * sqrt_a * shelf_alpha,
            )
        }
        ParametricBiquadDesign::HighShelf { gain_db } => {
            let a = 10.0_f32.powf(gain_db / 40.0);
            let sqrt_a = a.sqrt();
            let shelf_alpha = sin / 2.0 * ((a + 1.0 / a) * (1.0 / q - 1.0) + 2.0).sqrt();
            (
                a * ((a + 1.0) + (a - 1.0) * cos + 2.0 * sqrt_a * shelf_alpha),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                a * ((a + 1.0) + (a - 1.0) * cos - 2.0 * sqrt_a * shelf_alpha),
                (a + 1.0) - (a - 1.0) * cos + 2.0 * sqrt_a * shelf_alpha,
                2.0 * ((a - 1.0) - (a + 1.0) * cos),
                (a + 1.0) - (a - 1.0) * cos - 2.0 * sqrt_a * shelf_alpha,
            )
        }
        ParametricBiquadDesign::AllPass => (
            1.0 - alpha,
            -2.0 * cos,
            1.0 + alpha,
            1.0 + alpha,
            -2.0 * cos,
            1.0 - alpha,
        ),
        ParametricBiquadDesign::LowPass
        | ParametricBiquadDesign::HighPass
        | ParametricBiquadDesign::BandPass
        | ParametricBiquadDesign::Notch => unreachable!(),
    };
    BiquadCoefficients {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    }
    .validate()?;
    Ok(BiquadCoefficients {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    })
}

#[derive(Debug, Clone, PartialEq)]
/// Data type for fir kernel1d.
pub struct FirKernel1d {
    values: Vec<f32>,
}

impl FirKernel1d {
    /// Creates a new value.
    pub fn new(values: impl Into<Vec<f32>>) -> Result<Self> {
        let kernel = Self {
            values: values.into(),
        };
        kernel.validate()?;
        Ok(kernel)
    }

    /// Returns values.
    pub fn values(&self) -> &[f32] {
        &self.values
    }

    /// Validates this value.
    pub fn validate(&self) -> Result<()> {
        if self.values.is_empty() {
            return Err(invalid_argument("FIR kernel must not be empty"));
        }
        if self.values.iter().any(|value| !value.is_finite()) {
            return Err(invalid_argument("FIR kernel values must be finite"));
        }
        Ok(())
    }
}

/// Applies a centered FIR kernel to mono samples, zero-padding beyond boundaries.
pub fn apply_fir_mono(samples: &[f32], kernel: &FirKernel1d) -> Result<Vec<f32>> {
    validate_samples(samples, "samples")?;
    kernel.validate()?;
    let center = kernel.values().len() / 2;
    let mut output = Vec::with_capacity(samples.len());
    for index in 0..samples.len() {
        let mut acc = 0.0;
        for (tap_index, coefficient) in kernel.values().iter().copied().enumerate() {
            let sample_index = index as isize + tap_index as isize - center as isize;
            if (0..samples.len() as isize).contains(&sample_index) {
                acc += samples[sample_index as usize] * coefficient;
            }
        }
        if !acc.is_finite() {
            return Err(invalid_argument("FIR filtering produced non-finite values"));
        }
        output.push(acc);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resample::ResampleRatio;

    #[test]
    fn resample_and_filter_descriptors_validate() {
        let ratio = ResampleRatio::new(
            SampleRate::new(48_000).unwrap(),
            SampleRate::new(16_000).unwrap(),
        )
        .unwrap();
        assert!(ratio.as_f64() < 1.0);
        assert!(BiquadDesign::LowPass
            .design(SampleRate::new(48_000).unwrap(), 1_000.0, 0.707)
            .is_ok());
        assert!(FirKernel1d::new([0.25, 0.5, 0.25]).is_ok());
    }

    #[test]
    fn parametric_design_supports_eq_variants() {
        for design in [
            ParametricBiquadDesign::PeakingEq { gain_db: 3.0 },
            ParametricBiquadDesign::LowShelf { gain_db: -3.0 },
            ParametricBiquadDesign::HighShelf { gain_db: 3.0 },
            ParametricBiquadDesign::AllPass,
        ] {
            assert!(design_parametric_biquad(
                design,
                SampleRate::new(48_000).unwrap(),
                1_000.0,
                0.707
            )
            .is_ok());
        }
    }
}

//! Analysis windows and frame strides.

use media_core::Result;

use crate::validate::invalid_argument;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Variants describing window function.
pub enum WindowFunction {
    /// The rectangular variant.
    Rectangular,
    /// The hann variant.
    Hann,
    /// The hamming variant.
    Hamming,
    /// The blackman variant.
    Blackman,
}

impl WindowFunction {
    /// Returns coefficient.
    pub fn coefficient(self, index: usize, len: usize) -> f32 {
        if len <= 1 {
            return 1.0;
        }
        let phase = 2.0 * std::f32::consts::PI * index as f32 / (len - 1) as f32;
        match self {
            Self::Rectangular => 1.0,
            Self::Hann => 0.5 - 0.5 * phase.cos(),
            Self::Hamming => 0.54 - 0.46 * phase.cos(),
            Self::Blackman => 0.42 - 0.5 * phase.cos() + 0.08 * (2.0 * phase).cos(),
        }
    }

    /// Returns weights.
    pub fn weights(self, len: usize) -> Vec<f32> {
        (0..len).map(|index| self.coefficient(index, len)).collect()
    }

    /// Returns apply.
    pub fn apply(self, samples: &[f32]) -> Vec<f32> {
        samples
            .iter()
            .enumerate()
            .map(|(index, sample)| sample * self.coefficient(index, samples.len()))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Data type for window spec.
pub struct WindowSpec {
    /// The function value.
    pub function: WindowFunction,
    /// The len value.
    pub len: usize,
}

impl WindowSpec {
    /// Creates a new value.
    pub fn new(function: WindowFunction, len: usize) -> Result<Self> {
        let spec = Self { function, len };
        spec.validate()?;
        Ok(spec)
    }

    /// Validates this value.
    pub fn validate(self) -> Result<()> {
        if self.len == 0 {
            return Err(invalid_argument("window length must be greater than zero"));
        }
        Ok(())
    }

    /// Returns weights.
    pub fn weights(self) -> Vec<f32> {
        self.function.weights(self.len)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Data type for frame stride.
pub struct FrameStride {
    /// The frame size value.
    pub frame_size: usize,
    /// The hop size value.
    pub hop_size: usize,
}

impl FrameStride {
    /// Creates a new value.
    pub fn new(frame_size: usize, hop_size: usize) -> Result<Self> {
        if frame_size == 0 || hop_size == 0 {
            return Err(invalid_argument(
                "frame_size and hop_size must be greater than zero",
            ));
        }
        Ok(Self {
            frame_size,
            hop_size,
        })
    }

    /// Returns frame count.
    pub fn frame_count(self, samples_len: usize) -> usize {
        if samples_len < self.frame_size {
            return 0;
        }
        1 + (samples_len - self.frame_size) / self.hop_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_lengths_and_symmetry_match_expectations() {
        let weights = WindowFunction::Hann.weights(4);
        assert_eq!(weights.len(), 4);
        assert!((weights[0] - weights[3]).abs() < 1.0e-6);
    }
}

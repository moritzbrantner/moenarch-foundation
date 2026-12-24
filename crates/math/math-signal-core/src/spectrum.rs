//! Conversion between FFT bins and frequencies.

use media_core::Result;

use crate::resample::SampleRate;
use crate::validate::invalid_argument;

/// Returns FFT bin frequency.
pub fn fft_bin_frequency(bin: usize, fft_size: usize, sample_rate: SampleRate) -> Result<f32> {
    if fft_size == 0 {
        return Err(invalid_argument("fft_size must be greater than zero"));
    }
    if bin > fft_size / 2 {
        return Err(invalid_argument("fft bin must not exceed the Nyquist bin"));
    }
    Ok(bin as f32 * sample_rate.get() as f32 / fft_size as f32)
}

/// Returns frequency to FFT bin.
pub fn frequency_to_fft_bin(
    frequency_hz: f32,
    fft_size: usize,
    sample_rate: SampleRate,
) -> Result<usize> {
    if !frequency_hz.is_finite() || frequency_hz < 0.0 {
        return Err(invalid_argument(
            "frequency must be finite and non-negative",
        ));
    }
    if fft_size == 0 {
        return Err(invalid_argument("fft_size must be greater than zero"));
    }
    let nyquist = sample_rate.get() as f32 / 2.0;
    if frequency_hz > nyquist {
        return Err(invalid_argument("frequency must not exceed Nyquist"));
    }
    Ok((frequency_hz * fft_size as f32 / sample_rate.get() as f32).round() as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_frequency_helpers_round_trip() {
        let sample_rate = SampleRate::new(8_000).unwrap();
        let bin = frequency_to_fft_bin(1_000.0, 8, sample_rate).unwrap();
        assert_eq!(bin, 1);
        assert_eq!(fft_bin_frequency(bin, 8, sample_rate).unwrap(), 1_000.0);
    }
}

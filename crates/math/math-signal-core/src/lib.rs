#![doc = include_str!("../README.md")]

mod dtw;
mod filter;
mod level;
mod resample;
mod spectrum;
pub mod surface;
mod validate;
mod window;

pub use dtw::{dynamic_time_warping, DtwConfig, DtwReport};
pub use filter::{
    apply_fir_mono, design_parametric_biquad, BiquadCoefficients, BiquadDesign, FirKernel1d,
    ParametricBiquadDesign,
};
pub use level::{db_to_linear, linear_to_db, normalize_peak, signal_levels, SignalLevels};
pub use resample::{
    interpolate_at, resample_indices, resample_interleaved, resample_mono, InterpolationMode,
    ResampleRatio, ResampleSpec, SampleRate,
};
pub use spectrum::{fft_bin_frequency, frequency_to_fft_bin};
pub use window::{FrameStride, WindowFunction, WindowSpec};

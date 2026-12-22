use criterion::{criterion_group, criterion_main, Criterion};
use math_signal_core::{
    apply_fir_mono, resample_interleaved, signal_levels, FirKernel1d, InterpolationMode, SampleRate,
};
use std::hint::black_box;

fn samples(count: usize) -> Vec<f32> {
    (0..count)
        .map(|index| (index as f32 * 0.013).sin() * 0.8)
        .collect()
}

fn bench_signal(c: &mut Criterion) {
    let samples = samples(48_000);
    let kernel = FirKernel1d::new([0.25, 0.5, 0.25]).unwrap();
    c.bench_function("signal_levels_48k", |b| {
        b.iter(|| signal_levels(black_box(&samples)).unwrap())
    });
    c.bench_function("fir_apply_48k_3tap", |b| {
        b.iter(|| apply_fir_mono(black_box(&samples), black_box(&kernel)).unwrap())
    });
    c.bench_function("resample_stereo_24k_frames_48k_to_16k", |b| {
        b.iter(|| {
            resample_interleaved(
                black_box(&samples),
                2,
                SampleRate(48_000),
                SampleRate(16_000),
                InterpolationMode::Linear,
            )
            .unwrap()
        })
    });
    c.bench_function("resample_stereo_24k_frames_44k1_to_48k", |b| {
        b.iter(|| {
            resample_interleaved(
                black_box(&samples),
                2,
                SampleRate(44_100),
                SampleRate(48_000),
                InterpolationMode::Linear,
            )
            .unwrap()
        })
    });
}

criterion_group!(benches, bench_signal);
criterion_main!(benches);

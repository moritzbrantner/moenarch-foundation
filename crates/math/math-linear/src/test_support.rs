//! Helpers shared by the unit tests.

pub(crate) fn assert_close(left: f32, right: f32) {
    assert!((left - right).abs() < 1.0e-4, "expected {left} ≈ {right}");
}

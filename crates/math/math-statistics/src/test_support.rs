//! Helpers shared by the unit tests.

pub(crate) fn assert_close(left: f64, right: f64) {
    assert!(
        (left - right).abs() < 1.0e-10,
        "expected {left} to be close to {right}"
    );
}

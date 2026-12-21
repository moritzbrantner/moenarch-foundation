use runtime_core::{OperationId, SurfaceRequest};
use vector_analysis_core::{
    cosine_similarity, dot, euclidean_distance, l2_norm, manhattan_distance, mean_vector,
    surface::run_surface_operation, vector_stats, DenseVector,
};

#[test]
fn directions_are_independent_of_scale() {
    // The integer directions (3,4) and (-4,3) are orthogonal with length five.
    for scale in [f32::from_bits(1), f32::MIN_POSITIVE, 1.0, 2_f32.powi(125)] {
        let v = DenseVector::new([3.0 * scale, 4.0 * scale]).unwrap();
        let x = v.as_slice();
        assert_eq!(l2_norm(x).unwrap(), 5.0 * scale);
        assert_eq!(euclidean_distance(x, &[0.0; 2]).unwrap(), 5.0 * scale);
        assert_eq!(v.l2_normalized().unwrap().as_slice(), &[0.6, 0.8]);
        assert_eq!(cosine_similarity(x, &[-4.0, 3.0]).unwrap(), 0.0);
        assert_eq!(cosine_similarity(x, &[-3.0, -4.0]).unwrap(), -1.0);
    }
}

#[test]
fn intermediate_overflow_does_not_destroy_representable_results() {
    let m = f32::MAX;
    let v = DenseVector::new([m, m]).unwrap();
    assert_eq!(dot(&[m, m], &[m, -m]).unwrap(), 0.0);
    assert_eq!(cosine_similarity(v.as_slice(), v.as_slice()).unwrap(), 1.0);
    assert_eq!(
        v.l2_normalized().unwrap().as_slice(),
        &[std::f32::consts::FRAC_1_SQRT_2; 2]
    );
    let batch = [v.clone(), v.clone()];
    assert_eq!(mean_vector(&batch).unwrap(), v);
    assert_eq!(vector_stats(&batch).unwrap().mean, v.as_slice());
}

#[test]
fn overflowing_scalar_results_are_errors_including_on_the_wire() {
    let m = f32::MAX;
    assert!(l2_norm(&[m, m]).is_err());
    assert!(dot(&[m], &[2.0]).is_err());
    assert!(euclidean_distance(&[m], &[-m]).is_err());
    assert!(manhattan_distance(&[m], &[-m]).is_err());
    let request = SurfaceRequest {
        operation: OperationId::new("vector.distance"),
        input: serde_json::json!({"metric":"dot","left":[m],"right":[2.0]}),
    };
    assert!(run_surface_operation(request).is_err());
}

#[test]
fn pair_reductions_reject_invalid_components_even_when_multiplied_by_zero() {
    for metric in [
        dot,
        cosine_similarity,
        euclidean_distance,
        manhattan_distance,
    ] {
        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let bad = [1.0, invalid];
            let good = [1.0, 0.0];
            for (left, right, side) in [(&bad, &good, "left"), (&good, &bad, "right")] {
                let error = metric(left, right).unwrap_err();
                assert!(error
                    .to_string()
                    .contains(&format!("{side} vector components must be finite")));
            }
        }
        assert!(metric(&[], &[]).is_err());
        assert!(metric(&[1.0], &[1.0, 2.0]).is_err());
        assert!(metric(&[1.0, 2.0], &[1.0]).is_err());
    }
}

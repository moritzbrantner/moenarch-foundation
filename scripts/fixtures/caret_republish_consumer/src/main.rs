//! Issue #173 candidate consumer: the four republished crates resolve in one
//! graph with model-runtime 0.2.0 (runtime-core =0.2.2), which their published
//! 0.2.0 versions (runtime-core =0.2.1) could not.
use vector_analysis_core::DenseVector;
use vector_analysis_index::VectorRecord;

fn main() {
    let record = VectorRecord::new("east", DenseVector::new(vec![1.0, 0.0]).unwrap());
    let _linear = std::any::type_name::<math_linear::F64Matrix>();
    let _sparse = std::any::type_name::<math_sparse_data::SparseVector>();
    let _runtime = std::any::type_name::<model_runtime::ModelRuntimeBackend>();
    println!("caret republish candidate consumer ok: {}", record.id);
}

#![allow(clippy::result_large_err)] // the ONNX Runtime builder returns a large error type
//! Loading ONNX Runtime (from the `data/ai` folder, where `engine.rs` put it) and opening a model with it.

use std::path::Path;
use std::sync::OnceLock;

use ort::environment::Environment;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;

use super::engine::{runtime_path, RUNTIME_FILE};

/// The library can only be loaded once per run of the app; this keeps the answer (the environment, or why it failed).
static ENVIRONMENT: OnceLock<Result<std::sync::Arc<Environment>, String>> = OnceLock::new();

fn environment() -> Result<std::sync::Arc<Environment>, String> {
    ENVIRONMENT
        .get_or_init(|| {
            let library = runtime_path();
            if !library.is_file() {
                return Err(format!("{RUNTIME_FILE} has not been downloaded yet."));
            }
            let builder = ort::init_from(&library).map_err(|e| format!("Could not load ONNX Runtime ({e})."))?;
            builder.build().map_err(|e| format!("Could not start ONNX Runtime ({e}).")).map(std::sync::Arc::new)
        })
        .clone()
}

/// Open a model file. With `gpu` it runs on the graphics card through DirectML (any DirectX 12 GPU: NVIDIA, AMD, Intel);
/// otherwise on the CPU, using all but a couple of the PC's cores (FFmpeg is busy reading and writing frames meanwhile).
pub fn open_model(model: &Path, gpu: bool) -> Result<Session, String> {
    let env = environment()?;
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2).max(2));
    let fail = |e: String| format!("Could not open the model {} ({e}).", model.display());
    let builder = Session::builder(&env).map_err(|e| fail(e.to_string()))?;
    let builder = builder.with_optimization_level(GraphOptimizationLevel::Level3).map_err(|e| fail(e.to_string()))?;
    let builder = if gpu {
        // DirectML needs these two off; `error_on_failure` makes a missing/unsupported GPU an error (so we fall back to the CPU).
        builder
            .with_memory_pattern(false)
            .and_then(|b| b.with_parallel_execution(false))
            .and_then(|b| b.with_execution_providers([ort::ep::DirectML::default().build().error_on_failure()]))
            .map_err(|e| fail(e.to_string()))?
    } else {
        builder
    };
    let mut builder = builder.with_intra_threads(threads).map_err(|e| fail(e.to_string()))?;
    builder.commit_from_file(model).map_err(|e| fail(e.to_string()))
}

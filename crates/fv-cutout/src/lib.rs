//! AI background removal ("cut-out"). Two models: one for people in video (Robust Video Matting), one for products
//! and objects (U²-Net). Nothing is bundled: `engine` downloads ONNX Runtime and the model on first use into the app's
//! `data/ai` folder; `job` runs the model over a clip and saves a mask that the preview and the export use.

pub mod engine;
mod frames;
pub mod image_job;
pub mod job;
mod matter;
mod person;
mod product;
mod runtime;

pub use engine::Target;

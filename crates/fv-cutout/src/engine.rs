//! The AI cut-out engine: ONNX Runtime (the program that runs the models) and the two models, one for people and one
//! for products. None of it ships with the app. The interface asks first, then this downloads them into the app's
//! own `data/ai` folder, so uninstalling the app removes them too.
//!
//! Safety: every download is checked against a checksum (the models' are fixed below; ONNX Runtime's comes from the
//! package index next to the file), and only the one library file is taken out of the ONNX Runtime package.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use serde_json::Value;

use fv_media::data_folder::data_folder;
use fv_media::net;

/// What the cut-out is for: people in video (Robust Video Matting: soft hair edges, steady from frame to frame)
/// or products and objects (U²-Net: finds the main object in a picture).
pub use fv_core::model::look::CutoutTarget as Target;

/// A model file: its name in the `ai` folder, where it comes from, how big (for the dialog), and its SHA-256.
struct Model {
    file: &'static str,
    url: &'static str,
    sha256: &'static str,
    megabytes: u64,
}

const PERSON: Model = Model {
    file: "rvm_mobilenetv3.onnx",
    url: "https://github.com/PeterL1n/RobustVideoMatting/releases/download/v1.0.0/rvm_mobilenetv3_fp32.onnx",
    sha256: "88d4531297118f595bf2fd60f6f566aec2e559393802d1f436c380f0cbbd2828",
    megabytes: 15,
};

const PRODUCT: Model = Model {
    file: "u2netp.onnx",
    url: "https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx",
    sha256: "309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8",
    megabytes: 5,
};

/// ONNX Runtime's Windows build with DirectML (runs on any DirectX 12 graphics card, and on the CPU if there is none),
/// as published on PyPI by Microsoft. Two library files are taken out of the package.
const RUNTIME_INDEX: &str = "https://pypi.org/pypi/onnxruntime-directml/json";
const RUNTIME_ENTRIES: [&str; 2] = ["onnxruntime/capi/onnxruntime.dll", "onnxruntime/capi/DirectML.dll"];
pub const RUNTIME_FILE: &str = "onnxruntime.dll";
const DIRECTML_FILE: &str = "DirectML.dll";
const RUNTIME_MEGABYTES: u64 = 26;

/// The `data/ai` folder.
pub fn folder() -> PathBuf {
    data_folder("ai")
}

fn model_of(target: Target) -> &'static Model {
    match target {
        Target::Person => &PERSON,
        Target::Product => &PRODUCT,
    }
}

pub fn runtime_path() -> PathBuf {
    folder().join(RUNTIME_FILE)
}

pub fn model_path(target: Target) -> PathBuf {
    folder().join(model_of(target).file)
}

/// What is already downloaded.
#[derive(Debug, PartialEq)]
pub struct Status {
    pub runtime: bool,
    pub person: bool,
    pub product: bool,
}

pub fn status() -> Status {
    let present = |p: PathBuf| p.is_file();
    Status {
        runtime: present(runtime_path()) && present(folder().join(DIRECTML_FILE)),
        person: present(model_path(Target::Person)),
        product: present(model_path(Target::Product)),
    }
}

/// How much would have to be downloaded for this target (megabytes), for the question the interface asks.
pub fn download_size_mb(target: Target) -> u64 {
    let s = status();
    let model = model_of(target);
    let have_model = if target == Target::Person { s.person } else { s.product };
    (if s.runtime { 0 } else { RUNTIME_MEGABYTES }) + (if have_model { 0 } else { model.megabytes })
}

/// What the interface shows while this runs. `what` is the name of the thing being downloaded.
#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub what: &'static str,
    pub done: u64,
    pub total: u64,
}

/// From PyPI's answer, the newest Windows 64-bit package of ONNX Runtime: (address, SHA-256).
pub fn pick_runtime_package(index: &Value) -> Option<(String, String)> {
    index["urls"]
        .as_array()?
        .iter()
        .filter(|f| f["filename"].as_str().is_some_and(|n| n.ends_with("win_amd64.whl")))
        .find_map(|f| Some((f["url"].as_str()?.to_owned(), f["digests"]["sha256"].as_str()?.to_ascii_lowercase())))
}

/// Move a finished download into place (never leave a half-written file under the real name).
fn put_in_place(part: &Path, target: &Path) -> Result<(), String> {
    let _ = fs::remove_file(target);
    fs::rename(part, target).map_err(|e| format!("Could not save {}: {e}", target.display()))
}

fn install_model(target: Target, cancel: &AtomicBool, report: &dyn Fn(Progress)) -> Result<(), String> {
    let model = model_of(target);
    let what = if target == Target::Person { "person model" } else { "product model" };
    let dest = folder().join(model.file);
    let part = folder().join(format!("{}.part", model.file));
    let result = net::download(model.url, &part, what, cancel, &|done, total| report(Progress { what, done, total }));
    let hash = match result {
        Ok(hash) => hash,
        Err(e) => {
            let _ = fs::remove_file(&part);
            return Err(e);
        }
    };
    if hash != model.sha256 {
        let _ = fs::remove_file(&part);
        return Err(format!("The downloaded {what} did not match its checksum, so it was thrown away."));
    }
    put_in_place(&part, &dest)
}

fn install_runtime(cancel: &AtomicBool, report: &dyn Fn(Progress)) -> Result<(), String> {
    let what = "ONNX Runtime";
    let text = net::agent()
        .get(RUNTIME_INDEX)
        .call()
        .map_err(|e| format!("Could not reach the download site. Check your internet connection. ({e})"))?
        .into_string()
        .map_err(|e| e.to_string())?;
    let index: Value = serde_json::from_str(&text).map_err(|_| "Could not read the ONNX Runtime download list.")?;
    let (url, expected) = pick_runtime_package(&index).ok_or("Could not find ONNX Runtime for Windows in the download list.")?;

    let zip_part = folder().join("onnxruntime-download.part");
    let result = (|| {
        let hash = net::download(&url, &zip_part, what, cancel, &|done, total| report(Progress { what, done, total }))?;
        if hash != expected {
            return Err("The downloaded ONNX Runtime did not match its checksum, so it was thrown away.".to_owned());
        }
        // Take out the two library files; nothing else from the package is kept.
        let mut archive = zip::ZipArchive::new(File::open(&zip_part).map_err(|e| e.to_string())?).map_err(|e| format!("The download is not a valid package: {e}"))?;
        for entry_name in RUNTIME_ENTRIES {
            let file_name = entry_name.rsplit('/').next().unwrap_or(entry_name);
            let mut entry = archive.by_name(entry_name).map_err(|_| format!("The package did not contain {file_name}."))?;
            let dll_part = folder().join(format!("{file_name}.part"));
            let mut out = File::create(&dll_part).map_err(|e| format!("Could not write the library: {e}"))?;
            std::io::copy(&mut entry, &mut out).map_err(|e| format!("Could not unpack the library: {e}"))?;
            out.flush().map_err(|e| e.to_string())?;
            drop(out);
            put_in_place(&dll_part, &folder().join(file_name))?;
        }
        Ok(())
    })();
    let _ = fs::remove_file(&zip_part); // never leave the package behind
    result
}

/// Download whatever the target still needs (ONNX Runtime and/or its model).
pub fn install(target: Target, cancel: &AtomicBool, report: &dyn Fn(Progress)) -> Result<(), String> {
    let s = status();
    if !s.runtime {
        install_runtime(cancel, report)?;
    }
    let have_model = if target == Target::Person { s.person } else { s.product };
    if !have_model {
        install_model(target, cancel, report)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_windows_package_is_picked_from_the_index() {
        let index = json!({"urls": [
            {"filename": "onnxruntime-1.3.0-cp312-cp312-manylinux.whl", "url": "https://x/linux", "digests": {"sha256": "AA"}},
            {"filename": "onnxruntime_directml-1.3.0-cp312-cp312-win_amd64.whl", "url": "https://x/win", "digests": {"sha256": "BB"}},
            {"filename": "onnxruntime-1.3.0.tar.gz", "url": "https://x/src", "digests": {"sha256": "CC"}},
        ]});
        assert_eq!(pick_runtime_package(&index), Some(("https://x/win".into(), "bb".into())));
        assert_eq!(pick_runtime_package(&json!({"urls": []})), None);
        assert_eq!(pick_runtime_package(&json!({})), None);
    }

    #[test]
    fn the_checksums_are_well_formed() {
        for model in [&PERSON, &PRODUCT] {
            assert!(model.url.starts_with("https://"));
        }
        assert_eq!(PERSON.sha256.len(), 64);
        assert_eq!(PRODUCT.sha256.len(), 64, "u2netp checksum has the wrong length");
    }
}

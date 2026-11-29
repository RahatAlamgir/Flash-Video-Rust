//! Real runs of the AI models. They download about 46 MB the first time (ONNX Runtime and the models, into the
//! app's data folder), so they are ignored unless asked for:
//!
//! `$env:FV_FFMPEG_DIR = "C:\path\to\ffmpeg\bin"; $env:FLASH_TEST_VIDEO = "clip.mp4"; cargo test -p fv-cutout --test real_ai -- --ignored --nocapture`
//!
//! Optional: `FLASH_TEST_TARGET=product`, `FLASH_TEST_FROM=0`, `FLASH_TEST_SECONDS=3`, and for the picture test `FLASH_TEST_IMAGE=photo.jpg`.

use fv_cutout::{Target, engine, image_job, job};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

fn target() -> Target {
    if std::env::var("FLASH_TEST_TARGET").as_deref() == Ok("product") { Target::Product } else { Target::Person }
}

#[test]
#[ignore]
fn a_video_is_cut_out_into_a_mask_and_a_see_through_preview() {
    let target = target();
    let started = Instant::now();
    engine::install(target, &AtomicBool::new(false), &|_| {}).expect("install");
    println!("installed in {:?}: {:?}", started.elapsed(), engine::status());

    let from: f64 = std::env::var("FLASH_TEST_FROM").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let seconds: f64 = std::env::var("FLASH_TEST_SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(3.0);
    let request = job::Request { id: "test-video".into(), path: std::env::var("FLASH_TEST_VIDEO").expect("set FLASH_TEST_VIDEO"), from, to: from + seconds, target };
    let started = Instant::now();
    let done = job::run(&request, &AtomicBool::new(false), &|p| println!("{} {:.1}/{:.1}", p.stage, p.done, p.total)).expect("cut out");
    println!("cut out in {:?}", started.elapsed());
    assert!(Path::new(&done.mask_path).is_file() && Path::new(&done.preview_path).is_file());
    assert_eq!(job::preview_of(Path::new(&done.mask_path)), Path::new(&done.preview_path));
}

#[test]
#[ignore]
fn a_picture_is_saved_again_with_a_transparent_background() {
    let target = if std::env::var("FLASH_TEST_TARGET").as_deref() == Ok("person") { Target::Person } else { Target::Product };
    engine::install(target, &AtomicBool::new(false), &|_| {}).expect("install");
    let request = image_job::ImageRequest { id: "test-picture".into(), path: std::env::var("FLASH_TEST_IMAGE").expect("set FLASH_TEST_IMAGE"), target };
    let done = image_job::run(&request, &AtomicBool::new(false)).expect("cut out");
    println!("saved {}", done.path);
    assert!(Path::new(&done.path).is_file());
}

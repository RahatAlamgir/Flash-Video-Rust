//! Taking `ffmpeg.exe` and `ffprobe.exe` out of the downloaded zip (and nothing else).

use super::checks::wanted_name;
use super::{Progress, Stage};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

pub fn unpack(zip_path: &Path, folder: &Path, cancel: &AtomicBool, report: &dyn Fn(Progress)) -> Result<(), String> {
    let mut archive =
        zip::ZipArchive::new(File::open(zip_path).map_err(|e| e.to_string())?).map_err(|e| format!("The download is not a valid zip: {e}"))?;
    let mut found = 0u64;
    for i in 0..archive.len() {
        if cancel.load(Ordering::SeqCst) {
            return Err("The download was cancelled.".into());
        }
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = wanted_name(&entry.name().replace('\\', "/")) else { continue };

        // Write beside the real name first, so a half-written file is never mistaken for FFmpeg.
        let part = folder.join(format!("{name}.part"));
        let mut out = File::create(&part).map_err(|e| format!("Could not write {name}: {e}"))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| format!("Could not unpack {name}: {e}"))?;
        out.flush().map_err(|e| e.to_string())?;
        drop(out);
        let target = folder.join(name);
        let _ = fs::remove_file(&target);
        fs::rename(&part, &target).map_err(|e| format!("Could not save {name}: {e}"))?;
        found += 1;
        report(Progress { stage: Stage::Unpack, done: found, total: 2 });
    }
    if found < 2 {
        return Err("The download did not contain ffmpeg.exe and ffprobe.exe.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("flash-video-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn unpacking_puts_the_programs_in_the_folder_and_nothing_else() {
        let dir = temp_dir("unpack1");
        let zip_path = dir.join("test.zip");
        {
            let mut writer = zip::ZipWriter::new(File::create(&zip_path).unwrap());
            let options = zip::write::SimpleFileOptions::default();
            for (name, body) in
                [("build/bin/ffmpeg.exe", "A"), ("build/bin/ffprobe.exe", "B"), ("build/bin/ffplay.exe", "C"), ("build/README.txt", "D")]
            {
                writer.start_file(name, options).unwrap();
                writer.write_all(body.as_bytes()).unwrap();
            }
            writer.finish().unwrap();
        }
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();
        unpack(&zip_path, &out, &AtomicBool::new(false), &|_| {}).unwrap();
        let mut names: Vec<String> = fs::read_dir(&out).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, ["ffmpeg.exe", "ffprobe.exe"]);
        assert_eq!(fs::read_to_string(out.join("ffmpeg.exe")).unwrap(), "A");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_zip_without_both_programs_is_refused() {
        let dir = temp_dir("unpack2");
        let zip_path = dir.join("test.zip");
        {
            let mut writer = zip::ZipWriter::new(File::create(&zip_path).unwrap());
            writer.start_file("build/bin/ffmpeg.exe", zip::write::SimpleFileOptions::default()).unwrap();
            writer.write_all(b"A").unwrap();
            writer.finish().unwrap();
        }
        assert!(unpack(&zip_path, &dir, &AtomicBool::new(false), &|_| {}).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_stops_unpacking() {
        let dir = temp_dir("unpack3");
        let zip_path = dir.join("test.zip");
        {
            let mut writer = zip::ZipWriter::new(File::create(&zip_path).unwrap());
            writer.start_file("build/bin/ffmpeg.exe", zip::write::SimpleFileOptions::default()).unwrap();
            writer.write_all(b"A").unwrap();
            writer.finish().unwrap();
        }
        let err = unpack(&zip_path, &dir, &AtomicBool::new(true), &|_| {}).unwrap_err();
        assert!(err.contains("cancelled"));
        let _ = fs::remove_dir_all(&dir);
    }
}

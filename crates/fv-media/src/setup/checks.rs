//! Small checks used when downloading FFmpeg (all safety-related, all tested).

use std::time::Duration;

/// "release essentials" build from gyan.dev: the same build `winget install Gyan.FFmpeg` uses (about 80 MB).
/// This address redirects to the newest version's file.
pub const ZIP_URL: &str = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";
pub const HASH_URL: &str = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip.sha256";
/// The same files are also published on GitHub by the same person, which is usually much faster.
const GITHUB_DOWNLOADS: &str = "https://github.com/GyanD/codexffmpeg/releases/download";

/// The checksum file holds the hash first ("abc123...  file.zip" or just "abc123...").
pub fn parse_hash(text: &str) -> Option<String> {
    let hash = text.split_whitespace().next()?.to_ascii_lowercase();
    (hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit())).then_some(hash)
}

/// Which file inside the zip is one we want, and what to call it. Only the two programs, nothing else.
pub fn wanted_name(entry: &str) -> Option<&'static str> {
    if entry.ends_with("/bin/ffmpeg.exe") {
        Some("ffmpeg.exe")
    } else if entry.ends_with("/bin/ffprobe.exe") {
        Some("ffprobe.exe")
    } else {
        None
    }
}

/// From a file name like "ffmpeg-9.0.2-essentials_build.zip", the version ("9.0.2").
pub fn version_of(file_name: &str) -> Option<&str> {
    let rest = file_name.strip_prefix("ffmpeg-")?;
    let version = rest.strip_suffix("-essentials_build.zip")?;
    (!version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.')).then_some(version)
}

/// Where to try downloading from, best first: GitHub (when we can tell which version is newest), then gyan.dev itself.
pub fn download_urls() -> Vec<String> {
    let mut urls = Vec::new();
    // Ask gyan.dev which file "the newest" is, without following its redirect.
    let probe = ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(15)).build();
    if let Ok(response) = probe.get(ZIP_URL).call() {
        let file = response.header("Location").and_then(|l| l.rsplit('/').next()).map(str::to_owned);
        if let Some(file) = file
            && let Some(version) = version_of(&file)
        {
            urls.push(format!("{GITHUB_DOWNLOADS}/{version}/{file}"));
        }
    }
    urls.push(ZIP_URL.to_owned());
    urls
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_files_are_read_with_or_without_a_file_name() {
        let hash = "a".repeat(64);
        assert_eq!(parse_hash(&format!("{hash}  ffmpeg.zip\n")), Some(hash.clone()));
        assert_eq!(parse_hash(&hash.to_uppercase()), Some(hash));
        assert_eq!(parse_hash("<html>not found</html>"), None);
        assert_eq!(parse_hash("abc123"), None);
        assert_eq!(parse_hash(""), None);
    }

    #[test]
    fn the_version_is_read_from_the_file_name() {
        assert_eq!(version_of("ffmpeg-9.0.2-essentials_build.zip"), Some("9.0.2"));
        assert_eq!(version_of("ffmpeg-8.1-essentials_build.zip"), Some("8.1"));
        assert_eq!(version_of("ffmpeg-git-full.7z"), None);
        assert_eq!(version_of("evil.zip"), None);
        assert_eq!(version_of("ffmpeg--essentials_build.zip"), None);
    }

    #[test]
    fn only_the_two_programs_are_taken_from_the_zip() {
        assert_eq!(wanted_name("ffmpeg-8.0-essentials_build/bin/ffmpeg.exe"), Some("ffmpeg.exe"));
        assert_eq!(wanted_name("ffmpeg-8.0-essentials_build/bin/ffprobe.exe"), Some("ffprobe.exe"));
        assert_eq!(wanted_name("ffmpeg-8.0-essentials_build/bin/ffplay.exe"), None);
        assert_eq!(wanted_name("ffmpeg-8.0-essentials_build/doc/ffmpeg.exe"), None);
        assert_eq!(wanted_name("../../evil/bin/ffmpeg.exe.bat"), None);
    }
}

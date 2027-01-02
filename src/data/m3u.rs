use std::fs;
use std::path::{Path, PathBuf};

use crate::data::model::{is_valid_id, Track};
use crate::data::store::write_atomic;
use crate::media::local;

#[derive(Debug, Default)]
pub struct Imported {
    pub tracks: Vec<Track>,
    pub skipped: usize,
}

pub fn is_playlist_path(arg: &str) -> bool {
    let lower = arg.to_ascii_lowercase();
    (lower.ends_with(".m3u") || lower.ends_with(".m3u8"))
        && (lower.starts_with("file://") || !lower.contains("://"))
}

pub fn file_name(playlist: &str) -> String {
    let safe: String = playlist
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    format!("{}.m3u8", safe.trim().trim_start_matches('.'))
}

pub fn export(path: &Path, tracks: &[Track]) -> Result<(usize, usize), String> {
    let mut text = String::from("#EXTM3U\n");
    let mut written = 0;
    for track in tracks {
        let location = match local::path_for(&track.id) {
            Some(file) => file.to_string_lossy().into_owned(),
            None if local::is_local_id(&track.id) => continue,
            None => track.url(),
        };
        let seconds = track.duration.map_or(-1, i64::from);
        let label = format!("{} - {}", track.artist, track.title).replace(['\r', '\n'], " ");
        text.push_str(&format!("#EXTINF:{seconds},{label}\n{location}\n"));
        written += 1;
    }
    write_atomic(path, &text).map_err(|e| format!("{e:#}"))?;
    Ok((written, tracks.len() - written))
}

pub fn import(path: &Path) -> Result<Imported, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let base = path.parent().unwrap_or(Path::new("."));
    Ok(parse(&text, base))
}

fn parse(text: &str, base: &Path) -> Imported {
    let mut out = Imported::default();
    let mut info = None;
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            info = rest.split_once(',');
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match entry(line, info.take(), base) {
            Some(track) => out.tracks.push(track),
            None => out.skipped += 1,
        }
    }
    out
}

fn entry(location: &str, info: Option<(&str, &str)>, base: &Path) -> Option<Track> {
    let id = match youtube_id(location) {
        Some(id) => id,
        None => local::id_for(&resolve(location, base)?)?,
    };
    let label = info
        .map(|(_, label)| label.trim())
        .filter(|l| !l.is_empty());
    let (artist, title) = match label {
        Some(label) => label.split_once(" - ").unwrap_or(("Unknown", label)),
        None => ("Unknown", location),
    };
    Some(Track {
        id,
        title: title.to_string(),
        artist: artist.to_string(),
        artists: Vec::new(),
        album: None,
        duration: info.and_then(|(secs, _)| secs.trim().parse().ok()),
    })
}

fn youtube_id(location: &str) -> Option<String> {
    let (_, rest) = location.split_once("://")?;
    let (host, path) = rest.split_once('/')?;
    let id = match host.trim_start_matches("www.") {
        "youtu.be" => path,
        "youtube.com" | "music.youtube.com" | "m.youtube.com" => path
            .strip_prefix("watch?")?
            .split('&')
            .find_map(|pair| pair.strip_prefix("v="))?,
        _ => return None,
    };
    let id = id.split(['?', '&', '#']).next()?;
    is_valid_id(id).then(|| id.to_string())
}

fn resolve(location: &str, base: &Path) -> Option<PathBuf> {
    if let Some(rest) = location.strip_prefix("file://") {
        let decoded = percent_decode(rest.strip_prefix("localhost").unwrap_or(rest))?;
        let drive = decoded.as_bytes().get(2) == Some(&b':');
        let trimmed = if drive { &decoded[1..] } else { &decoded[..] };
        return Some(PathBuf::from(trimmed));
    }
    if location.contains("://") {
        return None;
    }
    Some(base.join(location))
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let escaped = (bytes[i] == b'%')
            .then(|| text.get(i + 1..i + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_playlist_paths() {
        assert!(is_playlist_path("mix.m3u"));
        assert!(is_playlist_path("C:\\Music\\Mix.M3U8"));
        assert!(!is_playlist_path("https://example.com/mix.m3u8"));
        assert!(!is_playlist_path("PLabc123"));
    }

    #[test]
    fn parses_youtube_entries_and_counts_the_rest() {
        let text = "\u{feff}#EXTM3U\r\n#EXTINF:215,A - B\r\nhttps://music.youtube.com/watch?v=dQw4w9WgXcQ\r\nmissing.mp3\r\n";
        let got = parse(text, Path::new("."));
        assert_eq!(got.skipped, 1);
        assert_eq!(got.tracks.len(), 1);
        assert_eq!(got.tracks[0].label(), "B — A");
        assert_eq!(got.tracks[0].duration, Some(215));
    }

    #[test]
    fn exports_and_imports_again() {
        let dir = std::env::temp_dir().join(format!("drift-m3u-{}", std::process::id()));
        let path = dir.join(file_name("a/b"));
        let track = Track {
            id: "dQw4w9WgXcQ".into(),
            title: "Song".into(),
            artist: "Artist".into(),
            artists: Vec::new(),
            album: None,
            duration: Some(10),
        };
        assert_eq!(export(&path, std::slice::from_ref(&track)), Ok((1, 0)));
        assert_eq!(import(&path).unwrap().tracks, [track]);
        fs::remove_dir_all(dir).unwrap();
    }
}

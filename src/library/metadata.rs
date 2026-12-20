use lofty::file::AudioFile;
use lofty::prelude::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::Accessor;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct TrackInfo {
    pub path: PathBuf,
    pub file_name: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: Option<Duration>,
    pub track_number: Option<u32>,
}

impl TrackInfo {
    /// Creates a fallback `TrackInfo` from the file path when tags cannot be read.
    pub fn from_path_fallback(path: &Path) -> Self {
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown.mp3")
            .to_string();
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&file_name)
            .to_string();

        Self {
            path: path.to_path_buf(),
            file_name,
            title,
            artist: "Artista desconocido".to_string(),
            album: "Álbum desconocido".to_string(),
            duration: None,
            track_number: None,
        }
    }
}

/// Reads ID3 metadata and audio duration from an MP3 file using `lofty`.
pub fn read_track_metadata(path: &Path) -> TrackInfo {
    let mut info = TrackInfo::from_path_fallback(path);

    let Ok(probe) = Probe::open(path) else {
        return info;
    };
    let Ok(tagged_file) = probe.read() else {
        return info;
    };

    let duration = tagged_file.properties().duration();
    if !duration.is_zero() {
        info.duration = Some(duration);
    }

    if let Some(tag) = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag())
    {
        if let Some(title) = tag.title().filter(|s| !s.trim().is_empty()) {
            info.title = title.trim().to_string();
        }
        if let Some(artist) = tag.artist().filter(|s| !s.trim().is_empty()) {
            info.artist = artist.trim().to_string();
        }
        if let Some(album) = tag.album().filter(|s| !s.trim().is_empty()) {
            info.album = album.trim().to_string();
        }
        info.track_number = tag.track();
    }

    info
}

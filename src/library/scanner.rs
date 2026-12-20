use super::metadata::{TrackInfo, read_track_metadata};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::{DirEntry, WalkDir};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistKind {
    /// All MP3 files recursively under `root_dir`.
    All,
    /// A specific subfolder inside `root_dir` acting as a playlist.
    Folder,
}

#[derive(Debug, Clone)]
pub struct PlaylistEntry {
    pub name: String,
    pub relative_path: String,
    pub path: PathBuf,
    pub kind: PlaylistKind,
    pub track_count: usize,
}

/// Returns `true` if `path` is a regular file with an `.mp3` extension (case-insensitive).
pub fn is_mp3(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mp3"))
}

fn is_hidden(entry: &DirEntry) -> bool {
    entry
        .file_name()
        .to_str()
        .is_some_and(|name| name.starts_with('.'))
}

/// Lists all playlist folders inside `root_dir`, plus a top-level "Todas" entry.
pub fn list_playlists(root_dir: &Path) -> Vec<PlaylistEntry> {
    if !root_dir.is_dir() {
        return Vec::new();
    }

    let mut total_mp3s = 0usize;
    let mut folder_counts: BTreeMap<PathBuf, usize> = BTreeMap::new();

    // First register all non-hidden subdirectories so empty playlist folders are visible too.
    for entry in WalkDir::new(root_dir)
        .min_depth(1)
        .into_iter()
        .filter_entry(|e| !is_hidden(e))
        .filter_map(Result::ok)
    {
        let path = entry.path();
        if path.is_dir() {
            folder_counts.entry(path.to_path_buf()).or_insert(0);
        } else if is_mp3(path) {
            total_mp3s += 1;
            if let Some(parent) = path.parent()
                && parent != root_dir
            {
                *folder_counts.entry(parent.to_path_buf()).or_insert(0) += 1;
            }
        }
    }

    let mut playlists = Vec::with_capacity(folder_counts.len() + 1);
    playlists.push(PlaylistEntry {
        name: "Todas las canciones".to_string(),
        relative_path: String::new(),
        path: root_dir.to_path_buf(),
        kind: PlaylistKind::All,
        track_count: total_mp3s,
    });

    for (folder_path, count) in folder_counts {
        let rel = folder_path
            .strip_prefix(root_dir)
            .unwrap_or(&folder_path)
            .to_string_lossy()
            .replace('\\', "/");
        playlists.push(PlaylistEntry {
            name: rel.clone(),
            relative_path: rel,
            path: folder_path,
            kind: PlaylistKind::Folder,
            track_count: count,
        });
    }

    playlists
}

/// Scans MP3 tracks for a given `PlaylistEntry` inside `root_dir`.
///
/// - `PlaylistKind::All` walks `root_dir` recursively.
/// - `PlaylistKind::Folder` reads only the MP3 files directly inside that playlist folder.
pub fn scan_tracks(playlist: &PlaylistEntry) -> Vec<TrackInfo> {
    let mut paths: Vec<PathBuf> = match playlist.kind {
        PlaylistKind::All => WalkDir::new(&playlist.path)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !is_hidden(e))
            .filter_map(Result::ok)
            .map(|e| e.into_path())
            .filter(|p| is_mp3(p))
            .collect(),
        PlaylistKind::Folder => fs::read_dir(&playlist.path)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| is_mp3(p))
            .collect(),
    };

    paths.sort();

    let mut tracks: Vec<TrackInfo> = paths.iter().map(|p| read_track_metadata(p)).collect();
    tracks.sort_by(|a, b| {
        a.track_number
            .cmp(&b.track_number)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    tracks
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("kolibri_lib_{name}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn lists_only_mp3_and_playlists_inside_root() {
        let root = temp_dir("scanner");
        fs::create_dir_all(root.join("Rock")).unwrap();
        fs::create_dir_all(root.join("Jazz")).unwrap();
        fs::create_dir_all(root.join(".hidden")).unwrap();

        fs::write(root.join("intro.mp3"), b"fake").unwrap();
        fs::write(root.join("notes.txt"), b"ignore").unwrap();
        fs::write(root.join("Rock/song1.mp3"), b"fake").unwrap();
        fs::write(root.join("Rock/cover.jpg"), b"ignore").unwrap();
        fs::write(root.join(".hidden/secret.mp3"), b"ignore").unwrap();

        let playlists = list_playlists(&root);
        assert_eq!(playlists.len(), 3);
        assert_eq!(playlists[0].kind, PlaylistKind::All);
        assert_eq!(playlists[0].track_count, 2);

        assert_eq!(playlists[1].name, "Jazz");
        assert_eq!(playlists[1].track_count, 0);

        assert_eq!(playlists[2].name, "Rock");
        assert_eq!(playlists[2].track_count, 1);

        let rock_tracks = scan_tracks(&playlists[2]);
        assert_eq!(rock_tracks.len(), 1);
        assert_eq!(rock_tracks[0].file_name, "song1.mp3");

        let all_tracks = scan_tracks(&playlists[0]);
        assert_eq!(all_tracks.len(), 2);

        let _ = fs::remove_dir_all(root);
    }
}

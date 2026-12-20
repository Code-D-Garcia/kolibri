pub mod metadata;
pub mod scanner;

pub use metadata::TrackInfo;
pub use scanner::{PlaylistEntry, list_playlists, scan_tracks};

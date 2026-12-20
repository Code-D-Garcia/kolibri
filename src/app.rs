use crate::audio::{AudioEvent, AudioHandle};
use crate::config::{AppConfig, RepeatMode};
use crate::library::{PlaylistEntry, TrackInfo, list_playlists, scan_tracks};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPane {
    Playlists,
    Tracks,
}

#[derive(Debug, Clone)]
pub struct InputModalState {
    pub input: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LayoutAreas {
    pub playlists_inner: Rect,
    pub tracks_inner: Rect,
    pub tracks_header_height: u16,
    pub progress_bar: Rect,
}

pub struct App {
    pub config: AppConfig,
    pub audio: AudioHandle,
    pub playlists: Vec<PlaylistEntry>,
    pub selected_playlist: usize,
    pub playlists_offset: usize,
    pub tracks: Vec<TrackInfo>,
    pub selected_track: usize,
    pub tracks_offset: usize,
    pub queue: Vec<TrackInfo>,
    pub queue_index: Option<usize>,
    pub now_playing: Option<TrackInfo>,
    pub position: Duration,
    pub duration: Option<Duration>,
    pub is_playing: bool,
    pub is_paused: bool,
    pub focus: FocusPane,
    pub focus_mode: bool,
    pub vinyl_angle: f64,
    pub tonearm_pos: f64,
    pub last_tick: Instant,
    pub root_modal: Option<InputModalState>,
    pub new_playlist_modal: Option<InputModalState>,
    pub show_help: bool,
    pub search_query: String,
    pub search_active: bool,
    pub areas: LayoutAreas,
    pub status_message: Option<(String, Instant)>,
    pub should_quit: bool,
}

impl App {
    pub fn new(config: AppConfig, audio: AudioHandle) -> Self {
        let mut app = Self {
            config,
            audio,
            playlists: Vec::new(),
            selected_playlist: 0,
            playlists_offset: 0,
            tracks: Vec::new(),
            selected_track: 0,
            tracks_offset: 0,
            queue: Vec::new(),
            queue_index: None,
            now_playing: None,
            position: Duration::ZERO,
            duration: None,
            is_playing: false,
            is_paused: false,
            focus: FocusPane::Playlists,
            focus_mode: false,
            vinyl_angle: 0.0,
            tonearm_pos: 0.0,
            last_tick: Instant::now(),
            root_modal: None,
            new_playlist_modal: None,
            show_help: false,
            search_query: String::new(),
            search_active: false,
            areas: LayoutAreas::default(),
            status_message: None,
            should_quit: false,
        };

        if app.config.root_dir.is_some() {
            app.reload_library();
        } else {
            let default_input = dirs::audio_dir()
                .or_else(dirs::home_dir)
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            app.root_modal = Some(InputModalState {
                input: default_input,
                error: None,
            });
        }

        app
    }

    pub fn reload_library(&mut self) {
        let Some(root) = self.config.root_dir.clone() else {
            self.playlists.clear();
            self.tracks.clear();
            return;
        };

        if !root.is_dir() {
            self.set_status(format!("La carpeta raíz no existe: {}", root.display()));
            self.playlists.clear();
            self.tracks.clear();
            return;
        }

        self.playlists = list_playlists(&root);

        if let Some(last) = &self.config.last_playlist
            && let Some(idx) = self
                .playlists
                .iter()
                .position(|p| &p.relative_path == last)
        {
            self.selected_playlist = idx;
        } else {
            self.selected_playlist = 0;
        }

        self.load_selected_playlist_tracks();
    }

    pub fn load_selected_playlist_tracks(&mut self) {
        if let Some(playlist) = self.playlists.get(self.selected_playlist) {
            self.config.last_playlist = Some(playlist.relative_path.clone());
            self.tracks = scan_tracks(playlist);
            self.selected_track = 0;
            self.tracks_offset = 0;
        } else {
            self.tracks.clear();
            self.selected_track = 0;
            self.tracks_offset = 0;
        }
    }

    /// Returns indices into `self.tracks` matching the active `search_query`.
    pub fn filtered_track_indices(&self) -> Vec<usize> {
        let query = self.search_query.trim().to_lowercase();
        if query.is_empty() {
            return (0..self.tracks.len()).collect();
        }
        self.tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                t.title.to_lowercase().contains(&query)
                    || t.artist.to_lowercase().contains(&query)
                    || t.album.to_lowercase().contains(&query)
                    || t.file_name.to_lowercase().contains(&query)
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status_message = Some((msg.into(), Instant::now()));
    }

    pub fn active_status(&self) -> Option<&str> {
        self.status_message.as_ref().and_then(|(msg, ts)| {
            if ts.elapsed() < Duration::from_secs(4) {
                Some(msg.as_str())
            } else {
                None
            }
        })
    }

    pub fn process_audio_events(&mut self) {
        while let Ok(event) = self.audio.event_rx.try_recv() {
            match event {
                AudioEvent::Started { path, duration } => {
                    self.is_playing = true;
                    self.is_paused = false;
                    self.position = Duration::ZERO;
                    if duration.is_some() {
                        self.duration = duration;
                    } else if let Some(track) = &self.now_playing
                        && track.path == path
                    {
                        self.duration = track.duration;
                    }
                }
                AudioEvent::Progress(pos) => {
                    self.position = pos;
                }
                AudioEvent::Paused(paused) => {
                    self.is_paused = paused;
                }
                AudioEvent::Stopped => {
                    self.is_playing = false;
                    self.is_paused = false;
                    self.position = Duration::ZERO;
                }
                AudioEvent::TrackEnded => {
                    self.handle_track_ended();
                }
                AudioEvent::Error(err) => {
                    self.is_playing = false;
                    self.is_paused = false;
                    self.set_status(err);
                }
            }
        }

        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f64();
        self.last_tick = now;
        if self.is_playing && !self.is_paused {
            self.vinyl_angle = (self.vinyl_angle + dt * 2.2) % std::f64::consts::TAU;
            self.tonearm_pos = (self.tonearm_pos + dt * 4.5).min(1.0);
        } else {
            self.tonearm_pos = (self.tonearm_pos - dt * 4.5).max(0.0);
        }
    }

    fn handle_track_ended(&mut self) {
        if self.queue.is_empty() {
            self.is_playing = false;
            self.is_paused = false;
            return;
        }

        match self.config.repeat_mode {
            RepeatMode::One => {
                if let Some(idx) = self.queue_index {
                    self.play_queue_index(idx);
                }
            }
            RepeatMode::All | RepeatMode::Off => {
                self.play_next_in_queue(self.config.repeat_mode == RepeatMode::All);
            }
        }
    }

    pub fn play_selected_track(&mut self) {
        let visible = self.filtered_track_indices();
        if visible.is_empty() {
            return;
        }
        self.queue = visible.iter().map(|&i| self.tracks[i].clone()).collect();
        let idx = self.selected_track.min(self.queue.len().saturating_sub(1));
        self.play_queue_index(idx);
    }

    fn play_queue_index(&mut self, idx: usize) {
        let Some(track) = self.queue.get(idx).cloned() else {
            return;
        };
        self.queue_index = Some(idx);
        self.now_playing = Some(track.clone());
        self.duration = track.duration;
        self.position = Duration::ZERO;
        self.audio.play(track.path);
    }

    pub fn play_next(&mut self) {
        self.play_next_in_queue(true);
    }

    pub fn play_previous(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        if self.position > Duration::from_secs(3) {
            self.audio.seek(Duration::ZERO);
            self.position = Duration::ZERO;
            return;
        }
        let len = self.queue.len();
        let prev = match self.queue_index {
            Some(i) if i > 0 => i - 1,
            _ => len - 1,
        };
        self.play_queue_index(prev);
    }

    fn play_next_in_queue(&mut self, wrap: bool) {
        let len = self.queue.len();
        if len == 0 {
            return;
        }
        if self.config.shuffle && len > 1 {
            let current = self.queue_index.unwrap_or(0);
            let seed = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as usize)
                .unwrap_or(1);
            let mut next = seed % len;
            if next == current {
                next = (current + 1) % len;
            }
            self.play_queue_index(next);
            return;
        }

        let next = match self.queue_index {
            Some(i) if i + 1 < len => Some(i + 1),
            Some(_) if wrap => Some(0),
            None => Some(0),
            _ => None,
        };

        if let Some(idx) = next {
            self.play_queue_index(idx);
        } else {
            self.is_playing = false;
            self.is_paused = false;
            self.position = Duration::ZERO;
        }
    }

    pub fn seek_relative(&mut self, delta_secs: i64) {
        if !self.is_playing {
            return;
        }
        let mut target = if delta_secs >= 0 {
            self.position
                .saturating_add(Duration::from_secs(delta_secs as u64))
        } else {
            self.position
                .saturating_sub(Duration::from_secs((-delta_secs) as u64))
        };
        if let Some(total) = self.duration {
            target = target.min(total);
        }
        self.position = target;
        self.audio.seek(target);
    }

    pub fn open_root_modal(&mut self) {
        let initial = self
            .config
            .root_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .or_else(|| dirs::audio_dir().map(|p| p.display().to_string()))
            .unwrap_or_default();
        self.root_modal = Some(InputModalState {
            input: initial,
            error: None,
        });
    }

    pub fn open_new_playlist_modal(&mut self) {
        if self.config.root_dir.is_none() {
            self.set_status("Primero vincula una carpeta raíz (o)");
            return;
        }
        self.new_playlist_modal = Some(InputModalState {
            input: String::new(),
            error: None,
        });
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        if self.root_modal.is_some() {
            self.handle_root_modal_key(key);
            return;
        }

        if self.new_playlist_modal.is_some() {
            self.handle_new_playlist_modal_key(key);
            return;
        }

        if self.show_help {
            if matches!(
                key.code,
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') | KeyCode::F(1)
            ) {
                self.show_help = false;
            }
            return;
        }

        if self.search_active {
            self.handle_search_key(key);
            return;
        }

        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('f') => {
                self.focus_mode = !self.focus_mode;
            }
            KeyCode::Esc => {
                if self.focus_mode {
                    self.focus_mode = false;
                } else if !self.search_query.is_empty() {
                    self.search_query.clear();
                    self.selected_track = 0;
                    self.tracks_offset = 0;
                }
            }
            KeyCode::Left if shift => self.seek_relative(-5),
            KeyCode::Right if shift => self.seek_relative(5),
            KeyCode::Char(',') => self.seek_relative(-5),
            KeyCode::Char('.') => self.seek_relative(5),
            KeyCode::Char(' ') => {
                if self.is_playing {
                    self.audio.toggle_pause();
                } else if !self.focus_mode {
                    self.play_selected_track();
                }
            }
            KeyCode::Char('x') => {
                self.audio.stop();
            }
            KeyCode::Char('?') | KeyCode::F(1) => {
                self.show_help = true;
            }
            KeyCode::Char('n') => self.play_next(),
            KeyCode::Char('p') => self.play_previous(),
            KeyCode::Char('+') | KeyCode::Char('=') => self.adjust_volume(0.05),
            KeyCode::Char('-') => self.adjust_volume(-0.05),
            KeyCode::Char('s') => {
                self.config.shuffle = !self.config.shuffle;
                let state = if self.config.shuffle { "ON" } else { "OFF" };
                self.set_status(format!("Shuffle: {state}"));
            }
            KeyCode::Char('r') => {
                self.config.repeat_mode = self.config.repeat_mode.next();
                self.set_status(format!("Repeat: {}", self.config.repeat_mode.label()));
            }
            _ if self.focus_mode => {}
            KeyCode::Char('/') => {
                self.search_active = true;
                self.focus = FocusPane::Tracks;
            }
            KeyCode::Tab => {
                self.focus = match self.focus {
                    FocusPane::Playlists => FocusPane::Tracks,
                    FocusPane::Tracks => FocusPane::Playlists,
                };
            }
            KeyCode::Left | KeyCode::Char('h') => self.focus = FocusPane::Playlists,
            KeyCode::Right | KeyCode::Char('l') => self.focus = FocusPane::Tracks,
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::Enter => match self.focus {
                FocusPane::Playlists => {
                    self.load_selected_playlist_tracks();
                    self.focus = FocusPane::Tracks;
                }
                FocusPane::Tracks => self.play_selected_track(),
            },
            KeyCode::Char('N') => self.open_new_playlist_modal(),
            KeyCode::Char('o') => self.open_root_modal(),
            KeyCode::Char('R') | KeyCode::F(5) => {
                self.reload_library();
                self.set_status("Biblioteca actualizada");
            }
            _ => {}
        }
    }

    fn try_seek_at(&mut self, col: u16, row: u16) -> bool {
        if rect_contains(self.areas.progress_bar, col, row)
            && self.is_playing
            && let Some(total) = self.duration
            && self.areas.progress_bar.width > 0
        {
            let ratio =
                (col - self.areas.progress_bar.x) as f64 / self.areas.progress_bar.width as f64;
            let target = total.mul_f64(ratio.clamp(0.0, 1.0));
            self.position = target;
            self.audio.seek(target);
            return true;
        }
        false
    }

    pub fn handle_mouse(&mut self, mouse: MouseEvent) {
        if self.root_modal.is_some() || self.new_playlist_modal.is_some() || self.show_help {
            return;
        }

        let col = mouse.column;
        let row = mouse.row;

        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if self.focus_mode {
                    self.try_seek_at(col, row);
                    return;
                }
                if rect_contains(self.areas.playlists_inner, col, row) {
                    self.focus = FocusPane::Playlists;
                    let clicked = self.playlists_offset + (row - self.areas.playlists_inner.y) as usize;
                    if clicked < self.playlists.len() && clicked != self.selected_playlist {
                        self.selected_playlist = clicked;
                        self.load_selected_playlist_tracks();
                    }
                } else if rect_contains(self.areas.tracks_inner, col, row) {
                    self.focus = FocusPane::Tracks;
                    let rel_y = row - self.areas.tracks_inner.y;
                    if rel_y >= self.areas.tracks_header_height {
                        let clicked =
                            self.tracks_offset + (rel_y - self.areas.tracks_header_height) as usize;
                        let visible_len = self.filtered_track_indices().len();
                        if clicked < visible_len {
                            if self.selected_track == clicked {
                                self.play_selected_track();
                            } else {
                                self.selected_track = clicked;
                            }
                        }
                    }
                } else {
                    self.try_seek_at(col, row);
                }
            }
            MouseEventKind::ScrollUp if !self.focus_mode => {
                if rect_contains(self.areas.playlists_inner, col, row) {
                    self.focus = FocusPane::Playlists;
                    self.move_selection(-1);
                } else if rect_contains(self.areas.tracks_inner, col, row) {
                    self.focus = FocusPane::Tracks;
                    self.move_selection(-1);
                }
            }
            MouseEventKind::ScrollDown if !self.focus_mode => {
                if rect_contains(self.areas.playlists_inner, col, row) {
                    self.focus = FocusPane::Playlists;
                    self.move_selection(1);
                } else if rect_contains(self.areas.tracks_inner, col, row) {
                    self.focus = FocusPane::Tracks;
                    self.move_selection(1);
                }
            }
            _ => {}
        }
    }

    fn handle_search_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.search_query.clear();
                self.search_active = false;
                self.selected_track = 0;
                self.tracks_offset = 0;
            }
            KeyCode::Enter => {
                self.search_active = false;
            }
            KeyCode::Backspace => {
                self.search_query.pop();
                self.selected_track = 0;
                self.tracks_offset = 0;
            }
            KeyCode::Char(c) => {
                self.search_query.push(c);
                self.selected_track = 0;
                self.tracks_offset = 0;
            }
            _ => {}
        }
    }

    fn handle_root_modal_key(&mut self, key: KeyEvent) {
        let Some(modal) = self.root_modal.as_mut() else {
            return;
        };

        match key.code {
            KeyCode::Esc => {
                if self.config.root_dir.is_some() {
                    self.root_modal = None;
                } else {
                    modal.error = Some("Debes vincular una carpeta raíz para continuar.".to_string());
                }
            }
            KeyCode::Backspace => {
                modal.input.pop();
                modal.error = None;
            }
            KeyCode::Char(c) => {
                modal.input.push(c);
                modal.error = None;
            }
            KeyCode::Enter => {
                let raw = modal.input.trim().to_string();
                let expanded = expand_tilde(&raw);
                match self.config.set_root_dir(expanded) {
                    Ok(()) => {
                        if let Err(err) = self.config.save() {
                            self.set_status(format!("No se pudo guardar config.toml: {err}"));
                        } else {
                            self.set_status("Carpeta raíz vinculada");
                        }
                        self.root_modal = None;
                        self.reload_library();
                    }
                    Err(err) => {
                        if let Some(m) = self.root_modal.as_mut() {
                            m.error = Some(format!("Ruta inválida: {err}"));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn handle_new_playlist_modal_key(&mut self, key: KeyEvent) {
        let Some(modal) = self.new_playlist_modal.as_mut() else {
            return;
        };

        match key.code {
            KeyCode::Esc => {
                self.new_playlist_modal = None;
            }
            KeyCode::Backspace => {
                modal.input.pop();
                modal.error = None;
            }
            KeyCode::Char(c) => {
                modal.input.push(c);
                modal.error = None;
            }
            KeyCode::Enter => {
                let name = modal.input.trim().to_string();
                match self.create_playlist_folder(&name) {
                    Ok(()) => {
                        self.new_playlist_modal = None;
                        self.set_status(format!("Playlist '{name}' creada"));
                    }
                    Err(err) => {
                        if let Some(m) = self.new_playlist_modal.as_mut() {
                            m.error = Some(err);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub fn create_playlist_folder(&mut self, name: &str) -> Result<(), String> {
        let root = self
            .config
            .root_dir
            .as_ref()
            .ok_or_else(|| "No hay carpeta raíz vinculada".to_string())?;

        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("El nombre no puede estar vacío.".to_string());
        }
        if trimmed.starts_with('/') || trimmed.starts_with('\\') || trimmed.contains("..") {
            return Err("Nombre de carpeta inválido.".to_string());
        }

        let target = root.join(trimmed);
        if target.exists() {
            return Err("Ya existe una carpeta con ese nombre.".to_string());
        }

        fs::create_dir_all(&target).map_err(|e| format!("Error al crear carpeta: {e}"))?;

        let rel = trimmed.replace('\\', "/");
        self.config.last_playlist = Some(rel);
        self.reload_library();
        Ok(())
    }

    fn move_selection(&mut self, delta: isize) {
        match self.focus {
            FocusPane::Playlists => {
                let len = self.playlists.len();
                if len == 0 {
                    return;
                }
                let next = (self.selected_playlist as isize + delta).clamp(0, len as isize - 1) as usize;
                if next != self.selected_playlist {
                    self.selected_playlist = next;
                    self.load_selected_playlist_tracks();
                }
            }
            FocusPane::Tracks => {
                let len = self.filtered_track_indices().len();
                if len == 0 {
                    return;
                }
                self.selected_track =
                    (self.selected_track as isize + delta).clamp(0, len as isize - 1) as usize;
            }
        }
    }

    fn adjust_volume(&mut self, delta: f32) {
        self.config.volume = (self.config.volume + delta).clamp(0.0, 1.0);
        self.audio.set_volume(self.config.volume);
    }

    pub fn shutdown(self) {
        let _ = self.config.save();
        self.audio.shutdown();
    }
}

fn rect_contains(rect: Rect, col: u16, row: u16) -> bool {
    col >= rect.x
        && col < rect.x.saturating_add(rect.width)
        && row >= rect.y
        && row < rect.y.saturating_add(rect.height)
}

fn expand_tilde(input: &str) -> PathBuf {
    if let Some(rest) = input.strip_prefix("~/")
        && let Some(home) = dirs::home_dir()
    {
        return home.join(rest);
    }
    if input == "~"
        && let Some(home) = dirs::home_dir()
    {
        return home;
    }
    PathBuf::from(input)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::metadata::TrackInfo;

    fn dummy_app() -> App {
        let audio = AudioHandle::spawn(0.8);
        let cfg = AppConfig {
            root_dir: None,
            volume: 0.8,
            shuffle: false,
            repeat_mode: RepeatMode::Off,
            last_playlist: None,
        };
        let mut app = App::new(cfg, audio);
        app.root_modal = None;
        app
    }

    #[test]
    fn search_filters_tracks_case_insensitively() {
        let mut app = dummy_app();
        app.tracks = vec![
            TrackInfo {
                path: PathBuf::from("a.mp3"),
                file_name: "a.mp3".into(),
                title: "Bohemian Rhapsody".into(),
                artist: "Queen".into(),
                album: "A Night at the Opera".into(),
                duration: None,
                track_number: None,
            },
            TrackInfo {
                path: PathBuf::from("b.mp3"),
                file_name: "b.mp3".into(),
                title: "Take Five".into(),
                artist: "Dave Brubeck".into(),
                album: "Time Out".into(),
                duration: None,
                track_number: None,
            },
        ];

        app.search_query = "queen".into();
        assert_eq!(app.filtered_track_indices(), vec![0]);

        app.search_query = "TIME".into();
        assert_eq!(app.filtered_track_indices(), vec![1]);

        app.search_query.clear();
        assert_eq!(app.filtered_track_indices(), vec![0, 1]);

        app.shutdown();
    }

    #[test]
    fn create_playlist_folder_rejects_invalid_and_creates_valid() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("kolibri_pl_{nanos}"));
        fs::create_dir_all(&root).unwrap();

        let mut app = dummy_app();
        app.config.root_dir = Some(root.clone());

        assert!(app.create_playlist_folder("").is_err());
        assert!(app.create_playlist_folder("../escape").is_err());
        assert!(app.create_playlist_folder("Synthwave").is_ok());
        assert!(root.join("Synthwave").is_dir());
        assert!(app.playlists.iter().any(|p| p.name == "Synthwave"));

        app.shutdown();
        let _ = fs::remove_dir_all(root);
    }
}

use crate::audio::{AudioEvent, AudioHandle};
use crate::config::{AppConfig, RepeatMode};
use crate::library::{PlaylistEntry, TrackInfo, list_playlists, scan_tracks};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPane {
    Playlists,
    Tracks,
}

#[derive(Debug, Clone)]
pub struct RootModalState {
    pub input: String,
    pub error: Option<String>,
}

pub struct App {
    pub config: AppConfig,
    pub audio: AudioHandle,
    pub playlists: Vec<PlaylistEntry>,
    pub selected_playlist: usize,
    pub tracks: Vec<TrackInfo>,
    pub selected_track: usize,
    pub queue: Vec<TrackInfo>,
    pub queue_index: Option<usize>,
    pub now_playing: Option<TrackInfo>,
    pub position: Duration,
    pub duration: Option<Duration>,
    pub is_playing: bool,
    pub is_paused: bool,
    pub focus: FocusPane,
    pub root_modal: Option<RootModalState>,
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
            tracks: Vec::new(),
            selected_track: 0,
            queue: Vec::new(),
            queue_index: None,
            now_playing: None,
            position: Duration::ZERO,
            duration: None,
            is_playing: false,
            is_paused: false,
            focus: FocusPane::Playlists,
            root_modal: None,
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
            app.root_modal = Some(RootModalState {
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

        // Restore last selected playlist if available.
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
        } else {
            self.tracks.clear();
            self.selected_track = 0;
        }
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
        if self.tracks.is_empty() {
            return;
        }
        self.queue = self.tracks.clone();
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

    pub fn open_root_modal(&mut self) {
        let initial = self
            .config
            .root_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .or_else(|| dirs::audio_dir().map(|p| p.display().to_string()))
            .unwrap_or_default();
        self.root_modal = Some(RootModalState {
            input: initial,
            error: None,
        });
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        if self.root_modal.is_some() {
            self.handle_modal_key(key);
            return;
        }

        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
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
            KeyCode::Char(' ') => {
                if self.is_playing {
                    self.audio.toggle_pause();
                } else {
                    self.play_selected_track();
                }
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
            KeyCode::Char('o') => self.open_root_modal(),
            KeyCode::Char('R') | KeyCode::F(5) => {
                self.reload_library();
                self.set_status("Biblioteca actualizada");
            }
            _ => {}
        }
    }

    fn handle_modal_key(&mut self, key: KeyEvent) {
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
                let len = self.tracks.len();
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

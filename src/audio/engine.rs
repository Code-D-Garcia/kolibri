use crossbeam_channel::{Receiver, Sender, after, select, unbounded};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum AudioCommand {
    Play(PathBuf),
    Pause,
    Resume,
    TogglePause,
    Stop,
    Seek(Duration),
    SetVolume(f32),
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum AudioEvent {
    Started {
        path: PathBuf,
        duration: Option<Duration>,
    },
    Progress(Duration),
    Paused(bool),
    Stopped,
    TrackEnded,
    Error(String),
}

pub struct AudioHandle {
    cmd_tx: Sender<AudioCommand>,
    pub event_rx: Receiver<AudioEvent>,
    _thread: JoinHandle<()>,
}

impl AudioHandle {
    /// Spawns the dedicated audio playback thread and returns a handle for communication.
    pub fn spawn(initial_volume: f32) -> Self {
        let (cmd_tx, cmd_rx) = unbounded();
        let (event_tx, event_rx) = unbounded();

        let thread = thread::Builder::new()
            .name("kolibri-audio".to_string())
            .spawn(move || run_audio_loop(cmd_rx, event_tx, initial_volume))
            .expect("failed to spawn audio thread");

        Self {
            cmd_tx,
            event_rx,
            _thread: thread,
        }
    }

    pub fn send(&self, cmd: AudioCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn play(&self, path: PathBuf) {
        self.send(AudioCommand::Play(path));
    }

    pub fn toggle_pause(&self) {
        self.send(AudioCommand::TogglePause);
    }

    pub fn stop(&self) {
        self.send(AudioCommand::Stop);
    }

    pub fn seek(&self, pos: Duration) {
        self.send(AudioCommand::Seek(pos));
    }

    pub fn set_volume(&self, volume: f32) {
        self.send(AudioCommand::SetVolume(volume.clamp(0.0, 1.0)));
    }

    pub fn shutdown(&self) {
        self.send(AudioCommand::Shutdown);
    }
}

struct PlayerState {
    _stream: OutputStream,
    stream_handle: OutputStreamHandle,
    sink: Option<Sink>,
    volume: f32,
    is_active: bool,
    is_paused: bool,
}

impl PlayerState {
    fn new(initial_volume: f32) -> Result<Self, String> {
        let (stream, stream_handle) =
            OutputStream::try_default().map_err(|e| format!("Audio output error: {e}"))?;
        Ok(Self {
            _stream: stream,
            stream_handle,
            sink: None,
            volume: initial_volume.clamp(0.0, 1.0),
            is_active: false,
            is_paused: false,
        })
    }

    fn play_file(&mut self, path: &Path) -> Result<Option<Duration>, String> {
        if let Some(old_sink) = self.sink.take() {
            old_sink.stop();
        }

        let file = File::open(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
        let decoder = Decoder::new(BufReader::new(file))
            .map_err(|e| format!("Decode error for {}: {e}", path.display()))?;
        let duration = decoder.total_duration();

        let sink = Sink::try_new(&self.stream_handle)
            .map_err(|e| format!("Cannot create audio sink: {e}"))?;
        sink.set_volume(self.volume);
        sink.append(decoder);
        sink.play();

        self.sink = Some(sink);
        self.is_active = true;
        self.is_paused = false;

        Ok(duration)
    }

    fn stop(&mut self) {
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
        self.is_active = false;
        self.is_paused = false;
    }
}

fn run_audio_loop(
    cmd_rx: Receiver<AudioCommand>,
    event_tx: Sender<AudioEvent>,
    initial_volume: f32,
) {
    let mut state = match PlayerState::new(initial_volume) {
        Ok(s) => s,
        Err(err) => {
            let _ = event_tx.send(AudioEvent::Error(err));
            // Still drain commands until Shutdown so the UI doesn't block.
            while let Ok(cmd) = cmd_rx.recv() {
                if matches!(cmd, AudioCommand::Shutdown) {
                    break;
                }
            }
            return;
        }
    };

    let tick_interval = Duration::from_millis(100);

    loop {
        let ticker = after(tick_interval);
        select! {
            recv(cmd_rx) -> msg => {
                let Ok(cmd) = msg else { break; };
                match cmd {
                    AudioCommand::Play(path) => {
                        match state.play_file(&path) {
                            Ok(duration) => {
                                let _ = event_tx.send(AudioEvent::Started { path, duration });
                            }
                            Err(err) => {
                                state.is_active = false;
                                state.is_paused = false;
                                let _ = event_tx.send(AudioEvent::Error(err));
                            }
                        }
                    }
                    AudioCommand::Pause => {
                        if let Some(sink) = &state.sink {
                            sink.pause();
                            state.is_paused = true;
                            let _ = event_tx.send(AudioEvent::Paused(true));
                        }
                    }
                    AudioCommand::Resume => {
                        if let Some(sink) = &state.sink {
                            sink.play();
                            state.is_paused = false;
                            let _ = event_tx.send(AudioEvent::Paused(false));
                        }
                    }
                    AudioCommand::TogglePause => {
                        if let Some(sink) = &state.sink {
                            if state.is_paused {
                                sink.play();
                                state.is_paused = false;
                            } else {
                                sink.pause();
                                state.is_paused = true;
                            }
                            let _ = event_tx.send(AudioEvent::Paused(state.is_paused));
                        }
                    }
                    AudioCommand::Stop => {
                        state.stop();
                        let _ = event_tx.send(AudioEvent::Stopped);
                    }
                    AudioCommand::Seek(pos) => {
                        if let Some(sink) = &state.sink {
                            if let Err(err) = sink.try_seek(pos) {
                                let _ = event_tx.send(AudioEvent::Error(format!("Seek failed: {err}")));
                            } else {
                                let _ = event_tx.send(AudioEvent::Progress(sink.get_pos()));
                            }
                        }
                    }
                    AudioCommand::SetVolume(vol) => {
                        state.volume = vol.clamp(0.0, 1.0);
                        if let Some(sink) = &state.sink {
                            sink.set_volume(state.volume);
                        }
                    }
                    AudioCommand::Shutdown => {
                        state.stop();
                        break;
                    }
                }
            }
            recv(ticker) -> _ => {
                if state.is_active {
                    if let Some(sink) = &state.sink {
                        if sink.empty() {
                            state.is_active = false;
                            state.is_paused = false;
                            let _ = event_tx.send(AudioEvent::TrackEnded);
                        } else if !state.is_paused {
                            let _ = event_tx.send(AudioEvent::Progress(sink.get_pos()));
                        }
                    }
                }
            }
        }
    }
}

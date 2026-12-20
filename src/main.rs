mod app;
mod audio;
mod config;
mod library;
mod ui;

use app::App;
use audio::AudioHandle;
use config::AppConfig;
use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use std::io::{self, Stdout};
use std::path::PathBuf;
use std::time::Duration;

fn main() -> io::Result<()> {
    let mut cfg = AppConfig::load().unwrap_or_default();

    // Optional `--root <path>` CLI argument to link a music root folder before launching TUI.
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--root"
            && let Some(path) = args.next()
            && let Err(err) = cfg.set_root_dir(PathBuf::from(path))
        {
            eprintln!("Error al configurar carpeta raíz: {err}");
            std::process::exit(1);
        }
    }

    install_panic_hook();
    let mut terminal = setup_terminal()?;

    let audio = AudioHandle::spawn(cfg.volume);
    let mut app = App::new(cfg, audio);

    let run_result = run_loop(&mut terminal, &mut app);

    app.shutdown();
    restore_terminal(&mut terminal)?;

    run_result
}

fn run_loop(terminal: &mut Terminal<CrosstermBackend<Stdout>>, app: &mut App) -> io::Result<()> {
    while !app.should_quit {
        app.process_audio_events();
        terminal.draw(|frame| ui::render(frame, app))?;

        if event::poll(Duration::from_millis(50))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    app.handle_key(key);
                }
                Event::Mouse(mouse) => {
                    app.handle_mouse(mouse);
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn setup_terminal() -> io::Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    Terminal::new(backend)
}

fn restore_terminal(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> io::Result<()> {
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()
}

fn install_panic_hook() {
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
        original_hook(panic_info);
    }));
}

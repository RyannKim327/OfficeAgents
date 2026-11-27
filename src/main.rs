mod actors;
mod app;
mod config;
mod opencode;
mod ui;
mod world;

use app::App;
use config::Config;
use crossterm::{
    cursor::Show,
    event::{DisableMouseCapture, EnableMouseCapture, Event, EventStream, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use futures_util::StreamExt;
use ratatui::{Terminal, backend::CrosstermBackend};
use std::{
    error::Error,
    io::{Stdout, stdout},
    time::Instant,
};
use tokio::time::{MissedTickBehavior, interval};

type Backend = CrosstermBackend<Stdout>;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let cfg = match Config::parse()? {
        Some(cfg) => cfg,
        None => {
            println!("{}", Config::usage());
            return Ok(());
        }
    };

    let mut terminal = setup_terminal()?;
    let result = run(&mut terminal, cfg).await;
    restore_terminal()?;
    result
}

fn setup_terminal() -> Result<Terminal<Backend>, Box<dyn Error>> {
    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen, EnableMouseCapture)?;
    let mut terminal = Terminal::new(Backend::new(stdout()))?;
    terminal.hide_cursor()?;
    Ok(terminal)
}

fn restore_terminal() -> Result<(), Box<dyn Error>> {
    disable_raw_mode()?;
    execute!(stdout(), LeaveAlternateScreen, DisableMouseCapture, Show)?;
    Ok(())
}

async fn run(terminal: &mut Terminal<Backend>, cfg: Config) -> Result<(), Box<dyn Error>> {
    let (mut app, mut agent_events) = App::new(cfg);
    let mut keys = EventStream::new();
    let mut ticker = interval(app.cfg.tick);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            event = keys.next() => match event {
                Some(Ok(Event::Key(key))) if key.kind == KeyEventKind::Press => app.handle_key(key),
                Some(Ok(Event::Mouse(mouse))) => app.handle_mouse(mouse),
                Some(Ok(Event::Resize(_, _))) | Some(Ok(_)) | Some(Err(_)) => {}
                None => break,
            },
            _ = ticker.tick() => app.tick(Instant::now()),
            Some(event) = agent_events.recv() => app.handle_event(event, Instant::now()),
        }

        terminal.draw(|frame| ui::draw(frame, &app))?;
        if app.should_quit {
            break;
        }
    }

    Ok(())
}

use crate::{
    analyzer::{heuristics::Flagged, secrets::Leak},
    config::CONFIG,
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    crossterm::{
        event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
        execute,
        style::Stylize,
        terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
    },
    layout::{Constraint, Layout},
    style::Color,
    text::Line,
    widgets::{Block, Paragraph, Wrap},
};
use std::{
    collections::HashSet,
    fs::File,
    io::{self, BufRead, BufReader},
};

/// Git redirects hook stdin, so the terminal is opened directly
/// (crossterm reads keyboard events from /dev/tty when stdin is not a tty).
const TTY: &str = if cfg!(windows) { "CONOUT$" } else { "/dev/tty" };
const TTY_IN: &str = if cfg!(windows) { "CONIN$" } else { "/dev/tty" };

/// Red blocking alert for detected secret leaks.
pub fn alert(leaks: &[Leak]) {
    eprintln!("\n{}\n", " KANKO: POTENTIAL SECRET LEAK - COMMIT BLOCKED ".white().on_red().bold());
    for l in leaks {
        eprintln!("  {} {}:{}", format!("[{}]", l.kind).red().bold(), l.file, l.line);
    }
    eprintln!("\n{}\n", "Remove the secret or move it to environment variables.".red());
}

/// Read one line typed on the terminal.
pub fn prompt(msg: &str) -> io::Result<String> {
    eprint!("{msg}");
    let mut line = String::new();
    BufReader::new(File::open(TTY_IN)?).read_line(&mut line)?;
    Ok(line.trim().to_owned())
}

/// Shisa Kanko review: one hunk at a time, advancing only after active attestation. `false` = aborted.
pub fn review(flagged: &[Flagged]) -> io::Result<bool> {
    let tty = File::options()
        .write(true)
        .open(TTY)
        .map_err(|e| io::Error::other(format!("no terminal available for review ({TTY}: {e})")))?;
    let mut term = Terminal::new(CrosstermBackend::new(tty))?;
    terminal::enable_raw_mode()?;
    execute!(term.backend_mut(), EnterAlternateScreen)?;
    let done = session(&mut term, flagged);
    terminal::disable_raw_mode()?;
    execute!(term.backend_mut(), LeaveAlternateScreen)?;
    term.show_cursor()?;
    done
}

fn session(term: &mut Terminal<CrosstermBackend<File>>, flagged: &[Flagged]) -> io::Result<bool> {
    let (mut i, mut scroll, mut input, mut seen, mut msg) = (0, 0u16, String::new(), HashSet::new(), "");
    while let Some(fl) = flagged.get(i) {
        term.draw(|f| draw(f, fl, (i + 1, flagged.len()), &input, scroll, msg))?;
        let Event::Key(k) = event::read()? else { continue };
        if k.kind != KeyEventKind::Press {
            continue;
        }
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        match k.code {
            KeyCode::Esc => return Ok(false),
            KeyCode::Char('c') if ctrl => return Ok(false),
            KeyCode::Char(c) if !ctrl => input.push(c),
            KeyCode::Backspace => _ = input.pop(),
            KeyCode::Up => scroll = scroll.saturating_sub(1),
            KeyCode::Down => scroll += 1,
            KeyCode::Enter => match attest(&input, &seen) {
                Ok(phrase) => {
                    seen.insert(phrase);
                    (i, scroll, msg) = (i + 1, 0, "");
                    input.clear();
                }
                Err(e) => msg = e,
            },
            _ => {}
        }
    }
    Ok(true)
}

/// Anti-laziness filter: requires enough distinct real words and forbids reusing phrases.
fn attest(input: &str, seen: &HashSet<String>) -> Result<String, &'static str> {
    let phrase = input.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let words = phrase
        .split(' ')
        .filter(|w| w.chars().collect::<HashSet<_>>().len() > 1)
        .collect::<HashSet<_>>()
        .len();
    if words < CONFIG.general.min_attestation_words {
        Err(" Enter more distinct real words ")
    } else if seen.contains(&phrase) {
        Err(" Phrase already used on another hunk ")
    } else {
        Ok(phrase)
    }
}

fn draw(f: &mut Frame, fl: &Flagged, (n, total): (usize, usize), input: &str, scroll: u16, msg: &str) {
    let [code, ask, field] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(fl.questions.len() as u16 + 2),
        Constraint::Length(3),
    ])
    .areas(f.area());
    let color = |l: &str| match l.chars().next() {
        Some('+') => Color::Green,
        Some('-') => Color::Red,
        _ => Color::Reset,
    };
    let diff: Vec<Line> = fl.hunk.lines.iter().map(|l| Line::styled(l.as_str(), color(l))).collect();
    let questions: Vec<Line> = fl.questions.iter().map(|q| Line::styled(format!("> {q}"), Color::Yellow)).collect();
    let title = format!(" Kanko {n}/{total} | {}:{} | risk {} ", fl.hunk.file, fl.hunk.start, fl.score);
    let hint = if msg.is_empty() {
        Line::raw(" Call: describe what this hunk does ")
    } else {
        Line::styled(msg, Color::Red)
    };

    f.render_widget(Paragraph::new(diff).scroll((scroll, 0)).block(Block::bordered().title(title)), code);
    f.render_widget(
        Paragraph::new(questions)
            .wrap(Wrap { trim: true })
            .block(Block::bordered().title(" Point ")),
        ask,
    );
    f.render_widget(
        Paragraph::new(input).block(
            Block::bordered()
                .title(hint)
                .title_bottom(" Enter confirm | Esc abort | Up/Down scroll "),
        ),
        field,
    );
    f.set_cursor_position((field.x + 1 + input.chars().count() as u16, field.y + 1));
}

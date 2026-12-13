use crate::analyzer::{attest, heuristics::Flagged, secrets::Leak};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    crossterm::{
        cursor,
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
    io::{self, BufRead, BufReader, IsTerminal},
};

const TTY: &str = if cfg!(windows) { "CONOUT$" } else { "/dev/tty" };
const TTY_IN: &str = if cfg!(windows) { "CONIN$" } else { "/dev/tty" };

struct TermGuard;

impl Drop for TermGuard {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
        if let Ok(mut tty) = File::options().write(true).open(TTY) {
            let _ = execute!(tty, LeaveAlternateScreen, cursor::Show);
        }
    }
}

/// Blocking alert for detected secret leaks (plain text when stderr is not a TTY).
pub fn alert(leaks: &[Leak]) {
    if io::stderr().is_terminal() {
        eprintln!("\n{}\n", " KANKO: POTENTIAL SECRET LEAK - COMMIT BLOCKED ".white().on_red().bold());
        for l in leaks {
            eprintln!("  {} {}:{}", format!("[{}]", l.kind).red().bold(), l.file, l.line);
        }
        eprintln!("\n{}\n", "Remove the secret or move it to environment variables.".red());
    } else {
        let list = leaks
            .iter()
            .map(|l| format!("[{}] {}:{}", l.kind, l.file, l.line))
            .collect::<Vec<_>>()
            .join(", ");
        eprintln!("kanko: secret leak blocked - {list}");
    }
}

/// Read one line typed on the terminal.
pub fn prompt(msg: &str) -> io::Result<String> {
    eprint!("{msg}");
    let mut line = String::new();
    BufReader::new(File::open(TTY_IN)?).read_line(&mut line)?;
    Ok(line.trim().to_owned())
}

pub fn has_tty() -> bool {
    File::options().write(true).open(TTY).is_ok()
}

/// Shisa Kanko review: one file at a time, advancing only after active attestation. `false` = aborted.
pub fn review(flagged: &[Flagged]) -> io::Result<bool> {
    let Ok(tty) = File::options().write(true).open(TTY) else {
        for fl in flagged {
            eprintln!("FLAGGED {}:{} (risk {})", fl.hunk.file, fl.hunk.start, fl.score);
            fl.questions.iter().for_each(|q| eprintln!("  > {q}"));
        }
        return Err(io::Error::other(
            "interactive review required (no TTY detected - commit from a terminal or run 'kanko check --dry-run')",
        ));
    };
    let mut term = Terminal::new(CrosstermBackend::new(tty))?;
    let _guard = TermGuard;
    terminal::enable_raw_mode()?;
    execute!(term.backend_mut(), EnterAlternateScreen)?;
    session(&mut term, flagged)
}

fn byte_at(s: &str, char_idx: usize) -> usize {
    s.char_indices().nth(char_idx).map_or(s.len(), |(i, _)| i)
}

fn session(term: &mut Terminal<CrosstermBackend<File>>, flagged: &[Flagged]) -> io::Result<bool> {
    let (mut i, mut scroll, mut pos) = (0, 0u16, 0usize);
    let (mut input, mut seen, mut msg) = (String::new(), HashSet::new(), String::new());
    while let Some(fl) = flagged.get(i) {
        let max_scroll = fl.hunk.lines.len().saturating_sub(1) as u16;
        term.draw(|f| draw(f, fl, (i + 1, flagged.len()), &input, pos, scroll, &msg))?;
        let Event::Key(k) = event::read()? else { continue };
        if k.kind != KeyEventKind::Press {
            continue;
        }
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        let len = input.chars().count();
        match k.code {
            KeyCode::Esc => return Ok(false),
            KeyCode::Char('c') if ctrl => return Ok(false),
            KeyCode::Char('u') if ctrl => {
                input.clear();
                pos = 0;
            }
            KeyCode::Char('w') if ctrl => {
                let end = byte_at(&input, pos);
                let trimmed = input[..end].trim_end();
                let start = trimmed
                    .rfind(char::is_whitespace)
                    .map_or(0, |idx| idx + trimmed[idx..].chars().next().map_or(1, char::len_utf8));
                input.replace_range(start..end, "");
                pos = input[..start].chars().count();
            }
            KeyCode::Char(c) if !ctrl => {
                input.insert(byte_at(&input, pos), c);
                pos += 1;
            }
            KeyCode::Backspace if pos > 0 => {
                let (s, e) = (byte_at(&input, pos - 1), byte_at(&input, pos));
                input.replace_range(s..e, "");
                pos -= 1;
            }
            KeyCode::Delete if pos < len => {
                let (s, e) = (byte_at(&input, pos), byte_at(&input, pos + 1));
                input.replace_range(s..e, "");
            }
            KeyCode::Left => pos = pos.saturating_sub(1),
            KeyCode::Right => pos = (pos + 1).min(len),
            KeyCode::Home => pos = 0,
            KeyCode::End => pos = len,
            KeyCode::Up => scroll = scroll.saturating_sub(1),
            KeyCode::Down => scroll = (scroll + 1).min(max_scroll),
            KeyCode::PageUp => scroll = scroll.saturating_sub(10),
            KeyCode::PageDown => scroll = (scroll + 10).min(max_scroll),
            KeyCode::Enter => match attest::verify(&input, &fl.hunk, &seen) {
                Ok(phrase) => {
                    seen.insert(phrase);
                    (i, scroll, pos) = (i + 1, 0, 0);
                    msg.clear();
                    input.clear();
                }
                Err(e) => msg = e,
            },
            _ => {}
        }
    }
    Ok(true)
}

fn draw(f: &mut Frame, fl: &Flagged, (n, total): (usize, usize), input: &str, pos: usize, scroll: u16, msg: &str) {
    let inner_w = f.area().width.saturating_sub(2).max(1) as usize;
    let ask_h: u16 = fl
        .questions
        .iter()
        .map(|q| (q.chars().count() + 2).div_ceil(inner_w) as u16)
        .sum::<u16>()
        + 2;
    let [code, ask, field] = Layout::vertical([Constraint::Fill(1), Constraint::Length(ask_h), Constraint::Length(3)]).areas(f.area());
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
    let hscroll = (pos + 1).saturating_sub(inner_w) as u16;

    f.render_widget(Paragraph::new(diff).scroll((scroll, 0)).block(Block::bordered().title(title)), code);
    f.render_widget(
        Paragraph::new(questions)
            .wrap(Wrap { trim: true })
            .block(Block::bordered().title(" Point ")),
        ask,
    );
    f.render_widget(
        Paragraph::new(input).scroll((0, hscroll)).block(
            Block::bordered()
                .title(hint)
                .title_bottom(" Enter confirm | Esc abort | Up/Down scroll | Left/Right edit "),
        ),
        field,
    );
    f.set_cursor_position((field.x + 1 + (pos as u16).saturating_sub(hscroll), field.y + 1));
}

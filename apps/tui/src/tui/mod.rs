mod view;
use crate::{NETWORKS, Network, Profile, Result};
use crossterm::{
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode as Key, KeyEventKind,
        KeyModifiers,
    },
    execute,
};
use std::{io, time::Duration};

#[derive(Default, PartialEq, Debug, Clone, Copy)]
enum Screen {
    #[default]
    Home,
    Networks,
    Address,
    Review,
    Refresh,
    Price,
}

#[derive(Default)]
struct App {
    screen: Screen,
    account: usize,
    network: usize,
    filter: String,
    address: String,
    message: String,
}
enum Action {
    Stay,
    Exit,
    Fetch,
    Quote,
}

impl App {
    fn results(&self) -> Vec<&'static Network> {
        let query = self.filter.to_ascii_lowercase();
        NETWORKS
            .iter()
            .enumerate()
            .filter(|(i, n)| {
                (i + 1).to_string() == query
                    || [n.name, n.slug, n.symbol]
                        .iter()
                        .any(|s| s.to_ascii_lowercase().contains(&query))
            })
            .map(|(_, n)| n)
            .collect()
    }
    fn selected(&self) -> &'static Network {
        self.results()[self.network]
    }
    fn home(&mut self) {
        *self = Self {
            account: self.account,
            ..Self::default()
        };
    }
    fn input(&mut self, s: &str) {
        if !s.is_ascii() || s.bytes().any(|c| c.is_ascii_control()) {
            self.message = "Use a single line of text".into();
            return;
        }
        let target = match self.screen {
            Screen::Networks => {
                self.network = 0;
                &mut self.filter
            }
            Screen::Address => &mut self.address,
            _ => return,
        };
        if target.len() + s.len() <= 128 {
            target.push_str(s)
        } else {
            self.message = "Input too long".into()
        }
    }
    fn key(&mut self, k: Key, p: &mut Profile) -> Action {
        self.message.clear();
        let count = p.accounts().len();
        if k == Key::Esc {
            match self.screen {
                Screen::Home => return Action::Exit,
                Screen::Address => {
                    self.address.clear();
                    self.screen = Screen::Networks
                }
                Screen::Price => self.screen = Screen::Networks,
                Screen::Review => self.screen = Screen::Address,
                _ => self.home(),
            }
            return Action::Stay;
        }
        match self.screen {
            Screen::Home => match k {
                Key::Char('q') => return Action::Exit,
                Key::Char('i' | '1') => self.screen = Screen::Networks,
                Key::Enter if count == 0 => self.screen = Screen::Networks,
                Key::Up => self.account = self.account.saturating_sub(1),
                Key::Down if self.account + 1 < count => self.account += 1,
                Key::Char('r') | Key::Enter if count > 0 => self.screen = Screen::Refresh,
                _ => {}
            },
            Screen::Networks => match k {
                Key::Up => self.network = self.network.saturating_sub(1),
                Key::Down if self.network + 1 < self.results().len() => self.network += 1,
                Key::Enter => {
                    if let Some(n) = self.results().get(self.network) {
                        if n.enabled() {
                            self.screen = Screen::Address
                        } else {
                            self.screen = Screen::Price
                        }
                    }
                }
                Key::Backspace => {
                    self.filter.pop();
                    self.network = 0
                }
                Key::Char(c) => self.input(&c.to_string()),
                _ => {}
            },
            Screen::Price => {
                if k == Key::Char('y') {
                    return Action::Quote;
                }
            }
            Screen::Address => match k {
                Key::Enter => {
                    if self.selected().validate(&self.address) {
                        self.screen = Screen::Review
                    } else {
                        self.message = "Invalid or unsupported address for this network".into()
                    }
                }
                Key::Backspace => {
                    self.address.pop();
                }
                Key::Char(c) => self.input(&c.to_string()),
                _ => {}
            },
            Screen::Review => {
                if let Key::Char(c @ ('y' | 's')) = k {
                    match p.import(self.selected(), self.address.clone()) {
                        Ok(i) => {
                            self.account = i;
                            self.home();
                            if c == 'y' {
                                return Action::Fetch;
                            }
                            self.message = "Saved offline".into()
                        }
                        Err(e) => self.message = e.into(),
                    }
                }
            }
            Screen::Refresh => {
                if k == Key::Char('y') {
                    self.home();
                    return Action::Fetch;
                }
            }
        }
        Action::Stay
    }
}

pub(super) fn run(mut p: Profile) -> Result<()> {
    let mut terminal = ratatui::try_init().map_err(|_| "Could not open terminal")?;
    let result = interactive(&mut terminal, &mut p);
    let _ = execute!(io::stdout(), DisableBracketedPaste);
    ratatui::restore();
    result.map_err(|_| "Terminal I/O failed")
}

fn interactive(t: &mut ratatui::DefaultTerminal, p: &mut Profile) -> io::Result<()> {
    execute!(io::stdout(), EnableBracketedPaste)?;
    let mut app = App::default();
    loop {
        t.draw(|f| app.draw(f, p))?;
        if !event::poll(Duration::from_secs(1))? {
            continue;
        }
        let event = event::read()?;
        let key = match event {
            Event::Paste(s) => {
                app.input(s.trim());
                continue;
            }
            Event::Key(k) if k.kind == KeyEventKind::Press => k,
            _ => continue,
        };
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                Key::Char('c') => break,
                Key::Char('u') => {
                    if app.screen == Screen::Address {
                        app.address.clear();
                    }
                    if app.screen == Screen::Networks {
                        app.filter.clear();
                        app.network = 0
                    }
                }
                _ => {}
            }
            continue;
        }
        let size = t.size()?;
        if !view::fits(size.width, size.height) {
            if matches!(key.code, Key::Esc | Key::Char('q')) {
                break;
            }
            continue;
        }
        match app.key(key.code, p) {
            Action::Stay => {}
            Action::Exit => break,
            Action::Quote => {
                app.message = "Fetching USD price…".into();
                t.draw(|f| app.draw(f, p))?;
                app.message = crate::price_only(app.selected());
            }
            Action::Fetch => {
                app.message = "Fetching balance and USD price…".into();
                t.draw(|f| app.draw(f, p))?;
                app.message = match p.refresh(app.account) {
                    Ok(errors) if errors.is_empty() => "Balance and price updated".into(),
                    Ok(errors) => errors.join(" · "),
                    Err(e) => e.into(),
                };
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn render(app: &App, profile: &Profile, w: u16, h: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| app.draw(f, profile)).unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    #[test]
    fn keyboard_import_and_refresh_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        assert!(render(&app, &p, 80, 24).contains("Import watch-only address"));
        app.key(Key::Enter, &mut p);
        app.input("near");
        app.key(Key::Enter, &mut p);
        app.input("invalid input");
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Address);
        assert!(render(&app, &p, 80, 24).contains("Invalid"));
        app.key(Key::Esc, &mut p);
        app.key(Key::Enter, &mut p);
        app.input("sample-fixture.near");
        app.key(Key::Enter, &mut p);
        let review = render(&app, &p, 50, 21);
        assert!(review.contains("coins.llama.fi") && review.contains("rpc.mainnet.near.org"));
        assert!(p.accounts().is_empty());
        assert!(matches!(app.key(Key::Char('s'), &mut p), Action::Stay));
        assert_eq!(p.accounts().len(), 1);
        let home = render(&app, &p, 80, 24);
        assert!(home.contains("Portfolio") && !home.contains("sample-fixture.near"));
        app.key(Key::Char('r'), &mut p);
        assert_eq!(app.screen, Screen::Refresh);
        app.key(Key::Esc, &mut p);
        assert_eq!(app.screen, Screen::Home);
        app.key(Key::Char('r'), &mut p);
        assert!(matches!(app.key(Key::Char('y'), &mut p), Action::Fetch));
    }

    #[test]
    fn scrolling_filtering_and_resize() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Enter, &mut p);
        app.key(Key::Down, &mut p);
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Price);
        let screen = render(&app, &p, 80, 24);
        assert!(screen.contains("Monero") && screen.contains("coins.llama.fi"));
        assert!(matches!(app.key(Key::Char('y'), &mut p), Action::Quote));
        assert!(p.accounts().is_empty());
        app.key(Key::Esc, &mut p);
        assert_eq!(app.screen, Screen::Networks);
        for _ in 0..32 {
            app.key(Key::Down, &mut p);
        }
        assert!(render(&app, &p, 50, 21).contains("X Layer"));
        app.input("no such network");
        app.key(Key::Enter, &mut p);
        assert!(render(&app, &p, 80, 24).contains("No match"));
        assert!(render(&app, &p, 24, 5).contains("Resize"));
    }
}

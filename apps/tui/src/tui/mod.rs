mod live;
mod theme;
mod view;
use crate::{Network, Profile, Result, watch_networks};
use crossterm::{
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode as Key, KeyEventKind,
        KeyModifiers,
    },
    execute,
};
use mnyawa_wallet::watch::{MAIN, NAME_LIMIT, WATCH_ONLY, valid_name};
use std::path::Path;
use std::{io, time::Duration};
use theme::THEMES;

#[derive(Default, PartialEq, Debug, Clone, Copy)]
enum Screen {
    #[default]
    Home,
    Themes,
    Wallets,
    Groups,
    RenameGroup,
    Group,
    Wallet,
    Source,
    Networks,
    Address,
    Review,
    Delete,
}

#[derive(Default)]
struct App {
    screen: Screen,
    theme: usize,
    account: usize,
    cursor: usize,
    group: String,
    wallet: String,
    creating: bool,
    network: usize,
    filter: String,
    address: String,
    message: String,
}
enum Action {
    Stay,
    Exit,
    FetchWallet(Vec<usize>),
    FetchNew(usize),
    SaveTheme,
}

fn destinations(p: &Profile, groups_only: bool) -> Vec<((&str, &str), usize)> {
    let mut locations = std::collections::BTreeMap::new();
    for (i, account) in p.accounts().iter().enumerate() {
        locations.entry(account.location()).or_insert(i);
    }
    let mut entries: Vec<_> = locations.into_iter().collect();
    if groups_only {
        entries.dedup_by_key(|((group, _), _)| *group);
    }
    entries
}

impl App {
    fn location<'a>(&self, p: &'a Profile) -> (&'a str, &'a str) {
        p.accounts()
            .get(self.account)
            .map_or((MAIN, WATCH_ONLY), |a| a.location())
    }

    fn selection(&self, p: &Profile) -> (Vec<Vec<usize>>, usize, usize) {
        let rows = p.wallet_rows(self.location(p));
        let row = rows.iter().position(|r| r.contains(&self.account)).unwrap();
        let network = rows[row].iter().position(|&i| i == self.account).unwrap();
        (rows, row, network)
    }

    fn results(&self) -> Vec<&'static Network> {
        let query = self.filter.to_ascii_lowercase();
        watch_networks()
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
            theme: self.theme,
            ..Self::default()
        };
    }
    fn save_theme(&mut self, dir: &Path) {
        if theme::save(dir, self.cursor).is_err() {
            self.message =
                "Could not save theme. Check local storage or press Esc to cancel.".into();
            return;
        }
        self.theme = self.cursor;
        self.home();
    }
    fn input(&mut self, s: &str) {
        if !s.is_ascii() || s.bytes().any(|c| c.is_ascii_control()) {
            self.message = "Use a single line of text".into();
            return;
        }
        let naming = matches!(
            self.screen,
            Screen::Group | Screen::Wallet | Screen::RenameGroup
        );
        let target = match self.screen {
            Screen::Group | Screen::RenameGroup => &mut self.group,
            Screen::Wallet => &mut self.wallet,
            Screen::Networks => {
                self.network = 0;
                &mut self.filter
            }
            Screen::Address => &mut self.address,
            _ => return,
        };
        if target.len() + s.len() <= if naming { NAME_LIMIT } else { 128 } {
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
                Screen::Wallet => self.screen = Screen::Group,
                Screen::Source => self.screen = Screen::Wallet,
                Screen::Networks if self.creating => self.screen = Screen::Source,
                Screen::Address => {
                    self.address.clear();
                    self.screen = Screen::Networks
                }
                Screen::Review => self.screen = Screen::Address,
                _ => self.home(),
            }
            return Action::Stay;
        }
        match self.screen {
            Screen::Home => match k {
                Key::Char('q') => return Action::Exit,
                Key::Char('t') => {
                    self.cursor = self.theme;
                    self.screen = Screen::Themes;
                }
                Key::Char('n') | Key::Enter if count == 0 || k == Key::Char('n') => {
                    self.creating = true;
                    self.screen = Screen::Group;
                }
                Key::Char('e') if count > 0 => {
                    self.group = self.location(p).0.into();
                    self.screen = Screen::RenameGroup;
                }
                Key::Char(c @ ('w' | 'g')) if count > 0 => {
                    let groups = c == 'g';
                    let current = self.location(p);
                    self.cursor = destinations(p, groups)
                        .iter()
                        .position(|(loc, _)| {
                            if groups {
                                loc.0 == current.0
                            } else {
                                *loc == current
                            }
                        })
                        .unwrap_or(0);
                    self.screen = if groups {
                        Screen::Groups
                    } else {
                        Screen::Wallets
                    };
                }
                Key::Char('i' | '1') => {
                    let (group, wallet) = self.location(p);
                    self.group = group.into();
                    self.wallet = wallet.into();
                    self.screen = Screen::Networks;
                }
                Key::Up | Key::Down | Key::Left | Key::Right if count > 0 => {
                    let (rows, row, network) = self.selection(p);
                    self.account = match k {
                        Key::Up if row > 0 => rows[row - 1][0],
                        Key::Down if row + 1 < rows.len() => rows[row + 1][0],
                        Key::Left if network > 0 => rows[row][network - 1],
                        Key::Right if network + 1 < rows[row].len() => rows[row][network + 1],
                        _ => self.account,
                    };
                }
                Key::Char('d') | Key::Delete if count > 0 => self.screen = Screen::Delete,
                Key::Char('r' | 'R') if count > 0 => {
                    return Action::FetchWallet(wallet_indices(self, p));
                }
                _ => {}
            },
            Screen::Themes => match k {
                Key::Up => self.cursor = self.cursor.saturating_sub(1),
                Key::Down if self.cursor + 1 < THEMES.len() => self.cursor += 1,
                Key::Enter => return Action::SaveTheme,
                _ => {}
            },
            Screen::Wallets | Screen::Groups => {
                let groups = self.screen == Screen::Groups;
                let entries = destinations(p, groups);
                match k {
                    Key::Up => self.cursor = self.cursor.saturating_sub(1),
                    Key::Down if self.cursor + 1 < entries.len() => self.cursor += 1,
                    Key::Enter => {
                        let (location, index) = entries[self.cursor];
                        let current = self.location(p);
                        let changed = if groups {
                            location.0 != current.0
                        } else {
                            location != current
                        };
                        self.home();
                        if changed {
                            self.account = index;
                            return Action::FetchWallet(wallet_indices(self, p));
                        }
                    }
                    _ => {}
                }
            }
            Screen::RenameGroup => match k {
                Key::Backspace => {
                    self.group.pop();
                }
                Key::Char(c) => self.input(&c.to_string()),
                Key::Enter => {
                    let old = self.location(p).0.to_owned();
                    match p.rename_group(&old, &self.group) {
                        Ok(()) => self.home(),
                        Err(error) => self.message = error.into(),
                    }
                }
                _ => {}
            },
            Screen::Group | Screen::Wallet => {
                let group = self.screen == Screen::Group;
                let default_group = self.location(p).0;
                let name = if group {
                    &mut self.group
                } else {
                    &mut self.wallet
                };
                match k {
                    Key::Backspace => {
                        name.pop();
                    }
                    Key::Char(c) => self.input(&c.to_string()),
                    Key::Enter => {
                        if name.is_empty() {
                            *name = if group { default_group } else { WATCH_ONLY }.into();
                        }
                        if !valid_name(name) {
                            self.message = "Use letters, numbers, spaces, dots, - or _. Remove spaces at the ends.".into();
                        } else if group {
                            self.screen = Screen::Wallet;
                        } else if p
                            .accounts()
                            .iter()
                            .any(|a| a.location() == (&self.group, &self.wallet))
                        {
                            self.message = "Wallet already exists. Choose another name or use i to add an account.".into();
                        } else {
                            self.screen = Screen::Source;
                        }
                    }
                    _ => {}
                }
            }
            Screen::Source => {
                if k == Key::Enter {
                    self.screen = Screen::Networks;
                }
            }
            Screen::Networks => match k {
                Key::Up => self.network = self.network.saturating_sub(1),
                Key::Down if self.network + 1 < self.results().len() => self.network += 1,
                Key::Enter if self.network < self.results().len() => self.screen = Screen::Address,
                Key::Backspace => {
                    self.filter.pop();
                    self.network = 0
                }
                Key::Char(c) => self.input(&c.to_string()),
                _ => {}
            },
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
                if k == Key::Char('y') {
                    match p.import_into(
                        self.selected(),
                        self.address.clone(),
                        &self.group,
                        &self.wallet,
                    ) {
                        Ok(i) => {
                            self.account = i;
                            self.home();
                            return Action::FetchNew(i);
                        }
                        Err(e) => self.message = e.into(),
                    }
                }
            }
            Screen::Delete => match k {
                Key::Char('n') | Key::Enter => self.home(),
                Key::Char('y') => {
                    let (group, wallet) = self.location(p);
                    let location = (group.to_owned(), wallet.to_owned());
                    let (_, row, _) = self.selection(p);
                    match p.delete_account(self.account) {
                        Ok(()) => {
                            let rows = p.wallet_rows((&location.0, &location.1));
                            self.account =
                                rows.get(row).or_else(|| rows.last()).map_or(0, |r| r[0]);
                            self.home();
                            self.message = "Account deleted from this device".into();
                            if rows.is_empty() {
                                return Action::FetchWallet(wallet_indices(self, p));
                            }
                        }
                        Err(e) => self.message = e.into(),
                    }
                }
                _ => {}
            },
        }
        Action::Stay
    }
}

pub(super) fn run(mut p: Profile, dir: &Path) -> Result<()> {
    let mut terminal = ratatui::try_init().map_err(|_| "Could not open terminal")?;
    let result = interactive(&mut terminal, &mut p, dir);
    let _ = execute!(io::stdout(), DisableBracketedPaste);
    ratatui::restore();
    result.map_err(|_| "Terminal I/O failed")
}

fn wallet_indices(app: &App, p: &Profile) -> Vec<usize> {
    p.wallet_rows(app.location(p))
        .into_iter()
        .flatten()
        .collect()
}

fn interactive(t: &mut ratatui::DefaultTerminal, p: &mut Profile, dir: &Path) -> io::Result<()> {
    execute!(io::stdout(), EnableBracketedPaste)?;
    let mut app = App {
        theme: theme::load(dir),
        ..App::default()
    };
    let mut live = live::Live::default();
    live.begin(p, wallet_indices(&app, p));
    loop {
        live.poll(p, &mut app);
        t.draw(|f| app.draw(f, p))?;
        if !event::poll(Duration::from_millis(if live.busy() { 100 } else { 1000 }))? {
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
                    if matches!(app.screen, Screen::Group | Screen::RenameGroup) {
                        app.group.clear();
                    }
                    if app.screen == Screen::Wallet {
                        app.wallet.clear();
                    }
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
            Action::FetchNew(i) => live.add(p, i),
            Action::Exit => break,
            Action::SaveTheme => app.save_theme(dir),
            Action::FetchWallet(indices) => live.begin(p, indices),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NETWORKS;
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
    fn themes_preview_cancel_and_persist_without_changing_wallet_data() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        assert!(render(&app, &p, 50, 21).contains("[t] Themes"));
        app.key(Key::Char('t'), &mut p);
        for (i, theme) in THEMES.iter().enumerate() {
            let mut terminal = Terminal::new(TestBackend::new(50, 21)).unwrap();
            terminal.draw(|f| app.draw(f, &p)).unwrap();
            assert_eq!(terminal.backend().buffer()[(0, 0)].bg, theme.background);
            let header = &terminal.backend().buffer()[(3, 1)];
            assert_eq!(header.fg, theme.background);
            assert_eq!(header.bg, theme.accent);
            assert_eq!(app.cursor, i);
            let screen = render(&app, &p, 50, 21);
            assert!(screen.contains(theme.name) && screen.contains("[Enter] Save"));
            app.key(Key::Down, &mut p);
        }
        app.key(Key::Esc, &mut p);
        assert_eq!(app.theme, 0);
        assert!(!dir.path().join("theme").exists());
        assert!(!dir.path().join("watch.json").exists());
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import(near, "sample-fixture.near".into()).unwrap();
        let path = dir.path().join("watch.json");
        let data = std::fs::read(&path).unwrap();
        assert!(render(&app, &p, 50, 21).contains("[t] Theme"));
        app.key(Key::Char('t'), &mut p);
        app.key(Key::Down, &mut p);
        assert!(matches!(app.key(Key::Enter, &mut p), Action::SaveTheme));
        app.save_theme(dir.path());
        assert_eq!(app.screen, Screen::Home);
        assert_eq!(THEMES[theme::load(dir.path())].name, "Lagoon");
        app.key(Key::Char('w'), &mut p);
        app.key(Key::Esc, &mut p);
        assert_eq!(app.theme, 1);
        assert_eq!(std::fs::read(path).unwrap(), data);
    }

    #[test]
    fn broken_theme_preference_and_failed_save_keep_the_default() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("theme"), "invalid").unwrap();
        assert_eq!(theme::load(dir.path()), 0);
        let mut app = App {
            screen: Screen::Themes,
            cursor: 1,
            ..App::default()
        };
        app.save_theme(&dir.path().join("missing"));
        assert_eq!(app.screen, Screen::Themes);
        assert_eq!(app.theme, 0);
        assert!(app.message.contains("Could not save"));
    }

    #[test]
    fn portfolio_panel_has_its_own_background_and_preserves_logo_colors() {
        use ratatui::style::Color;
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import(near, "sample-fixture.near".into()).unwrap();
        for width in [50, 80, 130] {
            let mut terminal = Terminal::new(TestBackend::new(width, 21)).unwrap();
            terminal.draw(|f| App::default().draw(f, &p)).unwrap();
            let logo = &terminal.backend().buffer()[(3, 1)];
            assert_eq!(logo.symbol(), "M");
            assert_eq!(logo.fg, Color::Rgb(23, 22, 25));
            assert_eq!(logo.bg, Color::Rgb(255, 88, 45));
            let buffer = terminal.backend().buffer();
            let key = buffer
                .content
                .windows(3)
                .position(|cells| cells.iter().map(|c| c.symbol()).eq(["[", "g", "]"]))
                .unwrap();
            for cell in &buffer.content[key..key + 3] {
                assert_eq!(cell.fg, THEMES[0].highlight);
            }
            assert_eq!(buffer.content[key + 4].fg, THEMES[0].text);
            let panel = buffer[(4, 2)].bg;
            assert_ne!(panel, buffer[(0, 2)].bg);
            assert_eq!(buffer[(4, 2)].symbol(), "M");
            assert_eq!(buffer[(4, 3)].symbol(), "T");
            assert_eq!(buffer[(4, 3)].bg, panel);
            assert_eq!(buffer[(width - 3, 3)].bg, panel);
        }
    }

    #[test]
    fn keyboard_import_and_direct_refresh() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        assert!(render(&app, &p, 80, 24).contains("Import watch-only address"));
        for _ in 0..4 {
            app.key(Key::Enter, &mut p);
        }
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
        assert!(matches!(
            app.key(Key::Char('y'), &mut p),
            Action::FetchNew(_)
        ));
        assert_eq!(p.accounts().len(), 1);
        let home = render(&app, &p, 80, 24);
        assert!(
            home.contains("Total Portfolio  Unavailable") && home.contains("sample-fixture.near")
        );
        for width in [50, 80, 130] {
            let screen = render(&app, &p, width, 21);
            assert!(screen.contains("[r] Refresh Wallet") && !screen.contains("Refresh Asset"));
            assert!(
                screen.contains("[free.rpc.fastnear.com]")
                    && screen.contains("[api.coingecko.com]")
            );
        }
        assert!(home.contains("rpc.mainnet.near.org") && home.contains("coins.llama.fi"));
        assert!(matches!(app.key(Key::Enter, &mut p), Action::Stay));
        assert!(matches!(
            app.key(Key::Char('r'), &mut p),
            Action::FetchWallet(_)
        ));
        assert_eq!(app.screen, Screen::Home);
    }

    #[test]
    fn narrow_details_show_the_entire_address() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        let address = format!("{}.near", "a".repeat(59));
        p.import(near, address.clone()).unwrap();
        let screen = render(&App::default(), &p, 50, 21);
        let compact: String = screen.chars().filter(|c| !matches!(c, ' ' | '│')).collect();
        assert!(compact.contains(&format!("Address{address}")));
        assert!(screen.contains("api.coingecko.com") && screen.contains("[q] Quit"));
    }

    #[test]
    fn table_never_shows_legacy_snapshots_as_live() {
        let dir = tempfile::tempdir().unwrap();
        let old = br#"{"version":1,"accounts":[{"network":"near","address":"first-fixture.near","balance":{"value":"1250000000000000000000000","time":10},"price":{"value":"2500000000000","time":20}},{"network":"near","address":"second-fixture.near","balance":{"value":"0","time":10}},{"network":"near","address":"third-fixture.near","balance":{"value":"123456789012345678901234","time":10}}]}"#;
        std::fs::write(dir.path().join("watch.json"), old).unwrap();
        let p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        for width in [50, 80, 130] {
            let screen = render(&app, &p, width, 24);
            assert!(screen.contains("Total Portfolio  Unavailable") && !screen.contains("$3.13"));
            assert!(
                screen.contains("first-fixture.near")
                    && !screen.contains("second")
                    && !screen.contains("…near")
            );
            let chars = screen.chars().collect::<Vec<_>>();
            let lines = chars
                .chunks(width as usize)
                .map(|line| line.iter().collect::<String>())
                .collect::<Vec<_>>();
            assert!(lines[0].trim().is_empty());
            assert!(lines[1].contains("Mnyala Wallet"));
            assert!(lines.iter().any(|line| line.starts_with("  Network")
                && line.contains("Price USD")
                && line.ends_with("USD Balance  ")));
            assert!(!screen.contains("1.25") && !screen.contains("$2.50"));
        }
        app.account = 2;
        let narrow = render(&app, &p, 50, 21);
        assert!(narrow.contains("third-fixture.near") && !narrow.contains("0.1234"));
    }

    #[test]
    fn balance_display_thresholds() {
        for (units, expected) in [
            ("0.000000", "0"),
            ("0.00009999", "<0.0001"),
            ("0.00010000", "0.0001"),
            ("123.456789", "123.4567"),
            ("100.000001", "100"),
            ("10", "10"),
        ] {
            assert_eq!(crate::compact_balance(units), expected);
        }
    }

    #[test]
    fn switch_refreshes_and_rename_stays_local() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        for (i, (group, wallet)) in [("Main", "First"), ("Main", "Other"), ("Travel", "First")]
            .into_iter()
            .enumerate()
        {
            p.import_into(near, format!("sample-{i}.near"), group, wallet)
                .unwrap();
        }
        let mut app = App::default();
        let home = render(&app, &p, 50, 21);
        assert!(
            home.contains("[g] Groups")
                && home.contains("[e] Edit Group")
                && home.contains("[q] Quit")
        );
        app.key(Key::Char('g'), &mut p);
        let picker = render(&app, &p, 50, 21);
        assert_eq!(picker.matches("Main").count(), 1);
        app.key(Key::Down, &mut p);
        assert!(matches!(app.key(Key::Enter, &mut p), Action::FetchWallet(ids) if ids == [2]));
        assert_eq!(app.location(&p), ("Travel", "First"));
        app.key(Key::Char('e'), &mut p);
        app.input("s");
        app.key(Key::Esc, &mut p);
        assert_eq!(app.location(&p).0, "Travel");
        app.key(Key::Char('g'), &mut p);
        app.key(Key::Up, &mut p);
        app.key(Key::Enter, &mut p);
        app.key(Key::Char('e'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("Main▏"));
        app.input("land");
        assert!(matches!(app.key(Key::Enter, &mut p), Action::Stay));
        assert_eq!(app.location(&p).0, "Mainland");
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.accounts()[1].location(), ("Mainland", "Other"));
        assert_eq!(p.accounts()[2].location(), ("Travel", "First"));
    }

    #[test]
    fn named_wallet_creation_switching_and_cancellation() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Enter, &mut p);
        app.input("bad/name");
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Group);
        app.key(Key::Esc, &mut p);
        assert!(!dir.path().join("watch.json").exists());
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import(near, "first-fixture.near".into()).unwrap();
        app.key(Key::Char('n'), &mut p);
        app.input("Savings");
        app.key(Key::Enter, &mut p);
        app.input("Travel");
        app.key(Key::Enter, &mut p);
        assert!(render(&app, &p, 50, 21).contains("Seed Phrase     Unavailable"));
        app.key(Key::Enter, &mut p);
        app.input("near");
        app.key(Key::Enter, &mut p);
        app.input("second-fixture.near");
        app.key(Key::Enter, &mut p);
        assert!(render(&app, &p, 50, 21).contains("Savings  /  Travel"));
        assert!(matches!(
            app.key(Key::Char('y'), &mut p),
            Action::FetchNew(_)
        ));
        assert_eq!(p.accounts()[1].location(), ("Savings", "Travel"));
        app.key(Key::Char('i'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("Savings  /  Travel"));
        app.key(Key::Esc, &mut p);
        app.key(Key::Char('w'), &mut p);
        let picker = render(&app, &p, 50, 21);
        assert!(picker.contains("Main  /  Watch Only") && picker.contains("Savings  /  Travel"));
        app.key(Key::Up, &mut p);
        assert!(matches!(app.key(Key::Enter, &mut p), Action::FetchWallet(ids) if ids == [0]));
        assert_eq!(app.account, 0);
        assert!(render(&app, &p, 50, 21).contains("Account 1/1"));
    }

    #[test]
    fn evm_network_selection_and_wallet_refresh() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        for slug in ["eth", "near", "base"] {
            let n = NETWORKS.iter().find(|n| n.slug == slug).unwrap();
            let address = if slug == "near" {
                "short.near".into()
            } else {
                format!("0x{}", "ab".repeat(20))
            };
            p.import(n, address).unwrap();
        }
        let home = render(&app, &p, 50, 21);
        assert!(home.contains("Ethereum") && home.contains("Base") && home.contains("Account 1/2"));
        assert!(!home.contains("short.near"));
        app.key(Key::Right, &mut p);
        let selected = render(&app, &p, 50, 21);
        assert!(selected.contains("2/2   Base") && selected.contains("mainnet.base.org"));
        assert!(matches!(
            app.key(Key::Char('r'), &mut p),
            Action::FetchWallet(_)
        ));
        assert_eq!(app.account, 2);
        app.key(Key::Down, &mut p);
        assert_eq!(app.account, 1);
    }

    #[test]
    fn wallet_refresh_includes_shared_networks_and_skips_other_wallets() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        assert!(matches!(app.key(Key::Char('R'), &mut p), Action::Stay));
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import_into(near, "other.near".into(), MAIN, "Other")
            .unwrap();
        for slug in ["eth", "base"] {
            let network = NETWORKS.iter().find(|n| n.slug == slug).unwrap();
            p.import(network, format!("0x{}", "ab".repeat(20))).unwrap();
        }
        p.import_into(near, "outside.near".into(), "Other", WATCH_ONLY)
            .unwrap();
        p.import(near, "inside.near".into()).unwrap();
        app.account = 2;
        let Action::FetchWallet(indices) = app.key(Key::Char('R'), &mut p) else {
            panic!("expected wallet refresh");
        };
        assert_eq!(app.account, 2);
        assert_eq!(indices, [1, 2, 4]);
        assert!(
            matches!(app.key(Key::Char('r'), &mut p),Action::FetchWallet(ids) if ids == indices)
        );
    }

    #[test]
    fn delete_requires_confirmation_and_returns_to_welcome() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        let address = format!("0x{}", "ab".repeat(20));
        for n in NETWORKS.iter().filter(|n| n.is_evm()) {
            p.import(n, address.clone()).unwrap();
        }
        assert!(render(&app, &p, 50, 21).contains("[d] Delete Account"));
        let before = std::fs::read(dir.path().join("watch.json")).unwrap();
        for cancel in [Key::Esc, Key::Enter, Key::Char('n')] {
            app.key(Key::Char('d'), &mut p);
            let screen = render(&app, &p, 50, 21);
            assert!(
                screen.contains("Ethereum")
                    && screen.contains("Base")
                    && screen.contains("X Layer")
            );
            assert!(screen.contains("Funds stay on-chain.") && !screen.contains(&address));
            app.key(cancel, &mut p);
            assert_eq!(app.screen, Screen::Home);
            assert_eq!(
                std::fs::read(dir.path().join("watch.json")).unwrap(),
                before
            );
        }
        app.key(Key::Delete, &mut p);
        assert!(
            matches!(app.key(Key::Char('y'), &mut p), Action::FetchWallet(ids) if ids.is_empty())
        );
        assert!(render(&app, &p, 50, 21).contains("Create wallet"));
        drop(p);
        assert!(Profile::open(dir.path()).unwrap().accounts().is_empty());
    }

    #[test]
    fn scrolling_filtering_and_resize() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Char('i'), &mut p);
        app.key(Key::Down, &mut p);
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Address);
        assert_eq!(app.selected().slug, "eth");
        assert!(p.accounts().is_empty());
        app.key(Key::Esc, &mut p);
        assert_eq!(app.screen, Screen::Networks);
        for query in ["monero", "xmr"] {
            app.input(query);
            assert!(app.results().is_empty());
            app.key(Key::Enter, &mut p);
            assert_eq!(app.screen, Screen::Networks);
            app.filter.clear();
        }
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

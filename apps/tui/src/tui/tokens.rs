use super::{App, Key, Profile, Result};
use mnyawa_wallet::watch::tokens::Preview;
use std::thread::{self, JoinHandle};

pub(super) fn standard(slug: &str) -> &'static str {
    match slug {
        "sol" => "SPL",
        "near" => "NEP-141",
        _ => "ERC-20",
    }
}

pub(super) fn kind(slug: &str) -> &'static str {
    match slug {
        "sol" => "Solana mint",
        "near" => "NEP-141 contract",
        _ => "ERC-20 contract",
    }
}

#[derive(Default)]
pub(super) struct TokenForm {
    pub input: String,
    pub label: Option<String>,
    pub lookup: Option<JoinHandle<Result<Preview>>>,
    pub preview: Option<Preview>,
}

impl TokenForm {
    pub fn poll(&mut self, message: &mut String) {
        if self.lookup.as_ref().is_some_and(|job| job.is_finished()) {
            let job = self.lookup.take().unwrap();
            match job.join().unwrap_or(Err("Token lookup failed")) {
                Ok(preview) => {
                    self.input.clear();
                    self.preview = Some(preview);
                }
                Err(e) => *message = e.into(),
            }
        }
    }
}

impl App {
    pub(super) fn holdings(&self, p: &Profile) -> Vec<(usize, Option<usize>, String)> {
        let query = self.filter.trim().to_ascii_lowercase();
        let matches = |s: &str| s.to_ascii_lowercase().contains(&query);
        let mut rows = Vec::new();
        for i in p.wallet_rows(self.location(p)).into_iter().flatten() {
            let a = &p.accounts()[i];
            let n = a.chain();
            let network =
                matches(n.name) || matches(n.slug) || (!self.hidden && matches(a.address()));
            let owner = if self.hidden {
                "••••"
            } else {
                a.address()
            };
            if network || matches(n.symbol) {
                rows.push((i, None, format!("{} · {} · {owner}", n.symbol, n.name)));
            }
            for (j, t) in a.tokens().iter().enumerate() {
                if network || matches(t.symbol()) || (!self.hidden && matches(t.id())) {
                    let id = if self.hidden { "••••" } else { t.id() };
                    rows.push((i, Some(j), format!("  {} · {} · {id}", t.symbol(), n.name)));
                }
            }
        }
        rows
    }

    pub(super) fn search_key(&mut self, k: Key, p: &mut Profile) {
        match k {
            Key::Char(c) => self.input(&c.to_string()),
            Key::Backspace => {
                self.filter.pop();
                self.cursor = 0;
            }
            Key::Up => self.cursor = self.cursor.saturating_sub(1),
            Key::Down if self.cursor + 1 < self.holdings(p).len() => self.cursor += 1,
            Key::Enter => {
                let rows = self.holdings(p);
                let Some(&(index, token, _)) = rows.get(self.cursor) else {
                    return;
                };
                if token.is_some()
                    && p.accounts()[index].tokens_collapsed()
                    && let Err(e) = p.toggle_tokens(index)
                {
                    self.message = e.into();
                    return;
                }
                if self.account != index && p.remember_network(index).is_err() {
                    self.message = "Could not save network selection".into();
                }
                self.account = index;
                self.token = token;
                self.filter.clear();
                self.screen = super::Screen::Home;
            }
            _ => {}
        }
    }

    pub(super) fn move_row(&mut self, k: Key, p: &mut Profile) {
        let (groups, group, network) = self.selection(p);
        let siblings = &groups[group];
        let next = match k {
            Key::Left | Key::Right => {
                let next = if k == Key::Left {
                    network.checked_sub(1)
                } else {
                    Some(network + 1)
                };
                next.and_then(|i| siblings.get(i)).map(|&i| (i, None))
            }
            _ => {
                let rows: Vec<_> = groups
                    .iter()
                    .flatten()
                    .flat_map(|&i| {
                        std::iter::once((i, None)).chain(
                            (0..p.accounts()[i].visible_tokens().len()).map(move |t| (i, Some(t))),
                        )
                    })
                    .collect();
                let Some(pos) = rows.iter().position(|&r| r == (self.account, self.token)) else {
                    return;
                };
                let next = if k == Key::Up {
                    pos.checked_sub(1)
                } else {
                    Some(pos + 1)
                };
                next.and_then(|i| rows.get(i)).copied()
            }
        };
        if let Some((account, token)) = next {
            if account != self.account
                && groups.iter().any(|g| g.len() > 1 && g.contains(&account))
                && p.remember_network(account).is_err()
            {
                self.message = "Could not save network selection".into();
            }
            self.account = account;
            self.token = token;
        }
    }

    pub(super) fn token_key(&mut self, k: Key, p: &mut Profile) {
        if self.form.lookup.is_some() {
            return;
        }
        let preview = self.form.preview.as_ref();
        let needs_label =
            preview.is_some_and(|v| v.token().symbol().is_empty()) && self.form.label.is_none();
        if needs_label && k == Key::Enter {
            if !mnyawa_chains::token::valid_symbol(&self.form.input) {
                self.message = "Use 1–16 letters, digits or . _ - $ with a letter or digit".into();
                return;
            }
            self.form.label = Some(std::mem::take(&mut self.form.input));
        } else if preview.is_some() && k == Key::Char('y') && !needs_label {
            let preview = self.form.preview.take().unwrap();
            match p.save_token(
                self.account,
                preview,
                self.form.label.as_deref().unwrap_or_default(),
            ) {
                Ok(pos) => {
                    self.home();
                    self.token = Some(pos);
                    self.message = "Token added".into();
                }
                Err(e) => {
                    self.home();
                    self.message = e.into();
                }
            }
        } else if preview.is_none() || needs_label {
            match k {
                Key::Char(c) => self.input(&c.to_string()),
                Key::Backspace => {
                    self.form.input.pop();
                }
                Key::Enter => match p.accounts()[self.account].preview_token(&self.form.input) {
                    Ok(fetch) => self.form.lookup = Some(thread::spawn(fetch)),
                    Err(e) => self.message = e.into(),
                },
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::{Screen, tests::render};

    fn check_row_colors(app: &App, p: &Profile, expected: &[(&str, ratatui::style::Color)]) {
        use ratatui::{Terminal, backend::TestBackend};
        let mut terminal = Terminal::new(TestBackend::new(90, 32)).unwrap();
        terminal.draw(|f| app.draw(f, p)).unwrap();
        for &(label, color) in expected {
            let row = terminal
                .backend()
                .buffer()
                .content
                .chunks(90)
                .find(|row| {
                    row.iter()
                        .map(|c| c.symbol())
                        .collect::<String>()
                        .contains(label)
                })
                .unwrap();
            assert!(
                row.iter()
                    .any(|c| c.symbol().starts_with(|c: char| c.is_ascii_digit()))
            );
            if label.ends_with("Token") {
                let ticker = row
                    .windows(4)
                    .find(|cells| cells.iter().map(|c| c.symbol()).collect::<String>() == "DEMO")
                    .unwrap();
                assert!(
                    ticker
                        .iter()
                        .all(|c| c.modifier.contains(ratatui::style::Modifier::BOLD))
                );
            }
            for cell in row.iter().filter(|c| c.symbol() != " ") {
                assert_eq!(cell.fg, color, "{label} {}", cell.symbol());
            }
        }
    }

    #[test]
    fn hyperliquid_rows_are_labeled_and_read_only() {
        let dir = tempfile::tempdir().unwrap();
        let owner = format!("0x{}", "af".repeat(20));
        let data = format!(
            r#"{{"version":16,"accounts":[
        {{"group":"Main","wallet":"Test","network":"hypercore","address":"{owner}",
        "balance":{{"value":"100000000","time":1}},
        "tokens":[{{"id":"spot:0","symbol":"USDC","decimals":2,"balance":{{"value":"210","time":1}}}},
        {{"id":"earn:150","symbol":"HYPE","decimals":2,"balance":{{"value":"150","time":1}}}}]}}
        ]}}"#
        );
        std::fs::write(dir.path().join("watch.json"), data).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        let screen = render(&app, &p, 86, 32);
        for (index, theme) in crate::tui::THEMES.iter().enumerate() {
            app.theme = index;
            check_row_colors(
                &app,
                &p,
                &[
                    ("├─ Spot", theme.holdings.spot),
                    ("└─ Earn", theme.holdings.earn),
                ],
            );
        }
        assert!(screen.contains("├─ Spot") && screen.contains("└─ Earn"));
        app.key(Key::Down, &mut p);
        app.key(Key::Down, &mut p);
        assert_eq!(app.token, Some(1));
        let screen = render(&app, &p, 50, 21);
        assert!(screen.contains("Earn · HYPE") && !screen.contains("Remove token"));
        app.key(Key::Enter, &mut p);
        let position = render(&app, &p, 80, 32);
        assert!(position.contains("Position details") && position.contains("1.5 HYPE"));
        assert!(!position.contains("Remove") && !position.contains("USDC"));
        app.key(Key::Delete, &mut p);
        assert!(app.details.is_some());
        app.key(Key::Esc, &mut p);
        app.key(Key::Delete, &mut p);
        assert_eq!(app.screen, Screen::Home);
        assert_eq!(p.accounts()[0].tokens().len(), 2);
    }

    #[test]
    fn token_near_group_selects_tokens_independently_of_stake_and_names() {
        let dir = tempfile::tempdir().unwrap();
        let owner = "ab".repeat(32);
        let data = format!(
            r#"{{"version":15,"accounts":[
        {{"group":"Main","wallet":"Test","network":"near","address":"{owner}",
          "stake":{{"balance":{{"value":"10250000000000000000000000","time":1}}}},
          "tokens":[{{"id":"sample.ft.near","symbol":"DEMO","decimals":6,"balance":{{"value":"2000000","time":1}}}}]}},
        {{"group":"Main","wallet":"Test","network":"near","address":"fixture.near"}}
        ]}}"#
        );
        std::fs::write(dir.path().join("watch.json"), data).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        let screen = render(&app, &p, 50, 21);
        assert!(screen.contains("[a] Add Token") && screen.contains("[n] Names"));
        let screen = render(&app, &p, 90, 32);
        for (index, theme) in crate::tui::THEMES.iter().enumerate() {
            app.theme = index;
            check_row_colors(
                &app,
                &p,
                &[
                    ("├─ Staked", theme.selected_holdings.staked),
                    ("└─ Token", theme.holdings.token),
                ],
            );
        }
        let cells = screen.chars().collect::<Vec<_>>();
        let stake = cells.iter().position(|&c| c == '├').unwrap();
        let token = cells.iter().position(|&c| c == '└').unwrap();
        assert_eq!(stake % 90, token % 90);
        assert!(screen.find("Staked").unwrap() < screen.find("DEMO").unwrap());
        app.key(Key::Char('a'), &mut p);
        let form = render(&app, &p, 50, 21);
        assert!(form.contains("NEP-141 contract ID") && form.contains("free.rpc.fastnear.com"));
        app.input("sample.ft.near");
        app.key(Key::Enter, &mut p);
        assert!(app.message.contains("already saved"));
        app.key(Key::Esc, &mut p);
        app.key(Key::Down, &mut p);
        assert_eq!((app.account, app.token), (0, Some(0)));
        let token = render(&app, &p, 90, 32);
        assert!(token.contains("└─ Token") && token.contains("NEP-141"));
        assert!(token.contains("sample.ft.near") && token.contains("free.rpc.fastnear.com"));
        app.key(Key::Right, &mut p);
        assert_eq!((app.account, app.token), (1, None));
        assert!(p.accounts()[1].preview_token("sample.ft.near").is_ok());
    }

    #[test]
    fn token_solana_mint_and_zero_fit_at_minimum_width() {
        let dir = tempfile::tempdir().unwrap();
        let mint = "JEKNVnkbo3jma5nREBBJCDoXFVeKkD56V3xKrvRmWxFG";
        let data = format!(
            r#"{{"version":13,"accounts":[{{
            "group":"Main","wallet":"Watch Only","network":"sol",
            "address":"US517G5965aydkZ46HS38QLi7UQiSojurfbQfKCELFx",
            "tokens":[{{"id":"{mint}","symbol":"SAMPLE","decimals":9,
            "balance":{{"value":"0","time":1}}}}]
        }}]}}"#
        );
        std::fs::write(dir.path().join("watch.json"), data).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Char('a'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("Solana mint"));
        app.input(mint);
        app.key(Key::Enter, &mut p);
        assert!(app.form.lookup.is_none() && app.message.contains("already saved"));
        app.key(Key::Esc, &mut p);
        app.key(Key::Down, &mut p);
        let screen = render(&app, &p, 50, 21);
        assert!(
            screen.contains("└─ Token")
                && screen.contains("SPL")
                && screen.contains(mint)
                && screen.contains("0.000000000")
                && screen.contains("SAMPLE")
        );
        assert_eq!(p.portfolio_usd(), (None, 2));
        app.key(Key::Enter, &mut p);
        for (w, h) in [(50, 21), (80, 24), (130, 40)] {
            let page = render(&app, &p, w, h);
            for label in [
                "Token details",
                "0 SAMPLE",
                "[Enter] Receive",
                "[a] Add token",
                "[d] Remove token",
                "[C] Copy mint",
                mint,
            ] {
                assert!(page.contains(label), "missing {label} at {w}");
            }
            assert!(!page.contains('▀'));
        }
        assert!(
            matches!(app.key(Key::Char('C'),&mut p),crate::tui::Action::CopyToken(id) if id==mint)
        );
        assert!(matches!(
            app.key(Key::Char('c'), &mut p),
            crate::tui::Action::CopyAddress
        ));
        for (key, screen) in [('a', Screen::Token), ('d', Screen::RemoveToken)] {
            app.key(Key::Char(key), &mut p);
            assert_eq!(app.screen, screen);
            app.key(Key::Esc, &mut p);
            assert!(render(&app, &p, 50, 21).contains("Token details"));
            assert_eq!(app.token, Some(0));
        }
        let details = render(&app, &p, 90, 60);
        assert!(details.contains("Token standard") && details.contains("SPL"));
        app.key(Key::Enter, &mut p);
        assert!(render(&app, &p, 90, 32).contains("Receive   SAMPLE"));
        app.details.as_mut().unwrap().copy(|value| {
            assert_eq!(value, p.accounts()[0].address());
            assert_ne!(value, mint);
            Ok(())
        });
        app.key(Key::Esc, &mut p);
        assert!(render(&app, &p, 50, 21).contains("Token details"));
        app.key(Key::Down, &mut p);
        app.key(Key::Esc, &mut p);
        assert!(app.details.is_none());
        assert_eq!((app.account, app.token), (0, Some(0)));
    }

    #[test]
    fn search_fold_mask_and_copy_are_local() {
        use super::super::Action;
        let dir = tempfile::tempdir().unwrap();
        let data=br#"{"version":16,"accounts":[
          {"group":"Main","wallet":"One","network":"near","address":"owner.near",
          "balance":{"value":"123456000000000000000000000","time":1},
          "stake":{"balance":{"value":"10250000000000000000000000","time":1}},
          "tokens":[{"id":"sample.ft.near","symbol":"DEMO","decimals":6,"balance":{"value":"7654321","time":1}}]},
          {"group":"Main","wallet":"Two","network":"near","address":"elsewhere.near"}]}"#;
        std::fs::write(dir.path().join("watch.json"), data).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Char(' '), &mut p);
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert!(p.accounts()[0].tokens_collapsed());
        assert!(!render(&app, &p, 80, 30).contains("DEMO"));
        app.key(Key::Down, &mut p);
        assert_eq!(app.token, None);
        app.key(Key::Char('h'), &mut p);
        app.key(Key::Char('/'), &mut p);
        app.input("elsewhere");
        assert!(render(&app, &p, 50, 21).contains("No matching holdings"));
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Search);
        app.key(Key::Esc, &mut p);
        app.key(Key::Char('/'), &mut p);
        app.input("deMo");
        let search = render(&app, &p, 50, 21);
        assert!(search.contains("DEMO") && !search.contains("sample.ft.near"));
        app.key(Key::Enter, &mut p);
        assert_eq!((app.account, app.token), (0, Some(0)));
        assert!(!p.accounts()[0].tokens_collapsed());
        let masked = render(&app, &p, 100, 35);
        assert!(masked.contains("••••"));
        for value in ["owner.near", "sample.ft.near", "123.456", "10.25", "7.654"] {
            assert!(!masked.contains(value));
        }
        app.key(Key::Enter, &mut p);
        assert!(app.details.is_none());
        app.key(Key::Char('h'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("7.654321"));
        assert!(
            matches!(app.key(Key::Char('c'),&mut p),Action::CopyToken(id) if id=="sample.ft.near")
        );
        app.key(Key::Char(' '), &mut p);
        assert_eq!(app.token, None);
    }

    #[test]
    fn token_rows_scroll_and_remove_only_the_selected_asset() {
        let dir = tempfile::tempdir().unwrap();
        let owner = format!("0x{}", "ab".repeat(20));
        let tokens=(1..=12).map(|i|format!(r#"{{"id":"0x{i:040x}","symbol":"T{i}","decimals":6,"balance":{{"value":"{i}000000","time":1}},"price":{{"value":"1000000000000","time":1}}}}"#)).collect::<Vec<_>>().join(",");
        let data = format!(
            r#"{{"version":13,"accounts":[
            {{"group":"Main","wallet":"Watch Only","network":"eth","address":"{owner}","tokens":[{tokens}]}},
            {{"group":"Main","wallet":"Watch Only","network":"base","address":"{owner}"}}
        ]}}"#
        );
        std::fs::write(dir.path().join("watch.json"), data).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        assert!(render(&app, &p, 50, 21).contains("[a] Add Token"));
        app.key(Key::Char('a'), &mut p);
        assert_eq!(app.screen, Screen::Token);
        let screen = render(&app, &p, 50, 21);
        assert!(screen.contains("ERC-20 contract") && screen.contains("coins.llama.fi"));
        app.input("bad");
        app.key(Key::Enter, &mut p);
        assert!(app.form.lookup.is_none() && app.message.contains("Invalid"));
        app.key(Key::Esc, &mut p);
        for pos in 0..12 {
            app.key(Key::Down, &mut p);
            assert_eq!(app.token, Some(pos));
        }
        for (w, h) in [(50, 21), (80, 24), (130, 40)] {
            let screen = render(&app, &p, w, h);
            assert!(
                screen.contains("└─ Token")
                    && screen.contains("ERC-20")
                    && screen.contains("12.000000")
                    && screen.contains("T12")
                    && screen.contains("coins.llama.fi"),
                "{w}"
            );
        }
        app.key(Key::Right, &mut p);
        assert_eq!((app.account, app.token), (1, None));
        app.key(Key::Up, &mut p);
        assert_eq!((app.account, app.token), (0, Some(11)));
        app.key(Key::Char('d'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("Remove T12"));
        app.key(Key::Esc, &mut p);
        assert_eq!(p.accounts()[0].tokens().len(), 12);
        app.key(Key::Delete, &mut p);
        app.key(Key::Char('y'), &mut p);
        assert_eq!(p.accounts()[0].tokens().len(), 11);
        assert_eq!(p.accounts().len(), 2);
        assert_eq!(app.token, None);
    }
}

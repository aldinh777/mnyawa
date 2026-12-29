use super::{Key, Result, theme::Theme};
use crate::Account;
use qrcode::{Color::Dark, EcLevel, QrCode};
use ratatui::{
    Frame,
    layout::Rect,
    style::Stylize,
    text::Line,
    widgets::{Block, Paragraph},
};
use std::cell::Cell;

pub(super) struct Details {
    address: String,
    qr: Option<QrCode>,
    alternate: bool,
    wide: bool,
    full_margin: bool,
    offset: Cell<usize>,
    message: Option<&'static str>,
}

impl Details {
    pub fn new(account: &Account) -> Self {
        let address = account.address().to_owned();
        let qr = QrCode::with_error_correction_level(address.as_bytes(), EcLevel::L).ok();
        Self {
            address,
            qr,
            alternate: false,
            wide: false,
            full_margin: false,
            offset: Cell::new(0),
            message: None,
        }
    }

    pub fn copy(&mut self, copy: impl FnOnce(&str) -> Result<()>) {
        self.message = Some(match copy(&self.address) {
            Ok(()) => "Address copied. Verify after pasting.",
            Err(e) => e,
        });
    }

    pub fn key(&mut self, k: Key) {
        self.message = None;
        let offset = self.offset.get();
        self.offset.set(match k {
            Key::Char('b') => {
                self.full_margin = !self.full_margin;
                self.alternate = false;
                0
            }
            Key::Char('w') => {
                self.wide = !self.wide;
                self.alternate = false;
                0
            }
            Key::Tab => {
                self.alternate = !self.alternate;
                0
            }
            Key::Home => 0,
            Key::Up => offset.saturating_sub(1),
            Key::Down => offset.saturating_add(1),
            Key::PageUp => offset.saturating_sub(8),
            Key::PageDown => offset.saturating_add(8),
            _ => offset,
        });
    }

    pub fn draw(&self, f: &mut Frame, account: &Account, selected: Option<usize>, theme: &Theme) {
        let area = f.area();
        let network = account.chain();
        let header = Rect::new(0, 0, area.width, 1);
        let footer = Rect::new(0, area.height - 1, area.width, 1);
        let mut title = Line::from(vec![
            format!(" {} ", network.symbol)
                .bg(theme.accent)
                .fg(theme.background)
                .bold(),
            format!("  {}", network.name).fg(theme.text).bold(),
        ]);
        f.render_widget(Block::new().bg(theme.panel), header);
        if title.width() + 22 <= usize::from(area.width) {
            title.push_span("   /   ".fg(theme.accent));
            title.push_span("Account details".fg(theme.muted));
        }
        f.render_widget(title.centered(), header);
        let mut warning = None;
        let mut tab = "Details";
        let mut showing_qr = false;
        if let Some(qr) = &self.qr {
            let margin = if self.full_margin { 4 } else { 2 };
            let side = qr.width() as u16 + margin * 2;
            let columns = if self.wide { 2 } else { 1 };
            let (w, h) = (side * columns, side.div_ceil(2));
            if w > area.width || h > area.height {
                warning = Some(format!("QR needs {} × {} or larger", w.max(50), h.max(21)));
                tab = "";
            } else if self.alternate == (h > area.height - 2 && !self.wide) {
                // When only the code fits, keep the controls until Tab or w requests full screen.
                showing_qr = true;
                let rect = Rect::new((area.width - w) / 2, (area.height - h) / 2, w, h);
                draw_qr(f, qr, rect, columns, usize::from(margin), theme);
                if h > area.height - 2 {
                    if let Some(message) = self.message {
                        f.render_widget(Block::new().bg(theme.background), area);
                        f.render_widget(
                            Line::from(message).fg(theme.highlight).centered(),
                            Rect::new(0, area.height / 2, area.width, 1),
                        );
                        f.render_widget(
                            Line::from("Press any key to return")
                                .fg(theme.muted)
                                .centered(),
                            footer,
                        );
                    }
                    return;
                } else {
                    self.overview(f, rect, account, selected, theme);
                }
            } else {
                tab = if h > area.height - 2 { "Full QR" } else { "QR" };
            }
        } else {
            tab = "";
            warning = Some("QR unavailable. Copy the address instead.".into());
        }
        if !showing_qr {
            let width = area.width.min(88) - 4;
            let body = Rect::new((area.width - width) / 2, 2, width, area.height - 4);
            self.report(f, body, account, selected, theme, warning);
        }
        let compact = area.width < 70;

        let mut actions = vec![
            ("c", if compact { "Copy" } else { "Copy address" }),
            (
                "w",
                match (self.wide, compact) {
                    (true, true) => "1×",
                    (false, true) => "2×",
                    (true, false) => "1× QR",
                    (false, false) => "2× QR",
                },
            ),
            ("b", "Border"),
        ];
        if !tab.is_empty() {
            actions.push((
                "Tab",
                match (compact, tab) {
                    (true, "Details") => "Info",
                    (true, "Full QR") => "QR",
                    _ => tab,
                },
            ));
        }
        actions.push(("Esc", "Back"));
        if !showing_qr && area.width >= 84 {
            actions.insert(0, ("↑↓", "Scroll"));
        }
        let mut bar = Line::default();
        for (key, label) in actions {
            if bar.width() > 0 {
                bar.push_span(if compact { " " } else { "  " });
            }
            bar.push_span(format!("[{key}]").fg(theme.highlight).bold());
            bar.push_span(format!(" {label}").fg(theme.text));
        }
        if let Some(message) = self.message {
            bar = Line::from(message).fg(theme.highlight).bold();
        }
        f.render_widget(Block::new().bg(theme.panel), footer);
        f.render_widget(bar.centered(), footer);
    }

    fn overview(
        &self,
        f: &mut Frame,
        qr: Rect,
        a: &Account,
        selected: Option<usize>,
        theme: &Theme,
    ) {
        let area = f.area();
        let row = |y| Rect::new(1, y, area.width - 2, 1);
        let width = usize::from(area.width - 2);
        let separator = || "   ·   ".fg(theme.accent);
        let (group, wallet) = a.location();
        let mut identity = Line::from(vec![
            format!("{group} / {wallet}").fg(theme.text).bold(),
            separator(),
            if a.derivation_path().is_some() {
                "BIP39"
            } else {
                "Watch only"
            }
            .fg(theme.muted),
        ]);
        if identity.width() > width {
            identity = Line::from(format!("{group} / {wallet}")).bold();
        }
        let gap = qr.y.saturating_sub(1);
        if gap > 0 {
            let mut y = qr.y - 1 - (gap / 3);
            if let Some(path) = a.derivation_path() {
                if gap >= 3 {
                    y -= 1;
                    f.render_widget(Line::from(path).fg(theme.muted).centered(), row(y + 1));
                } else if identity.width() + 7 + path.len() <= width {
                    identity.push_span(separator());
                    identity.push_span(path.fg(theme.muted));
                }
            }
            f.render_widget(identity.centered(), row(y));
        }

        // Brackets stay outside the quiet zone, even at the exact-fit width.
        if qr.x >= 1 {
            for (y, l, r) in [(qr.y, "╭", "╮"), (qr.bottom() - 1, "╰", "╯")] {
                for (x, s) in [(qr.x - 1, l), (qr.right(), r)] {
                    f.render_widget(Line::from(s).fg(theme.accent), Rect::new(x, y, 1, 1));
                }
            }
        }
        let room = area.height - qr.bottom() - 1;
        let parts = self.address.as_bytes().chunks(width.min(88));
        if parts.len() > usize::from(room) {
            return;
        }
        let spare = room - parts.len() as u16;
        let mut y = qr.bottom() + (spare + 1) / 3;
        if spare >= 6 {
            f.render_widget(
                Line::from("──  ACCOUNT ADDRESS  ──")
                    .fg(theme.muted)
                    .centered(),
                row(y - 1),
            );
        }
        for part in parts {
            let s = std::str::from_utf8(part).expect("ASCII account address");
            let line = if s.len() > 16 {
                Line::from(vec![
                    s[..6].fg(theme.highlight).bold(),
                    s[6..s.len() - 6].fg(theme.text),
                    s[s.len() - 6..].fg(theme.highlight).bold(),
                ])
            } else {
                Line::from(s).fg(theme.highlight).bold()
            };
            f.render_widget(line.centered(), row(y));
            y += 1;
        }
        if spare == 0 {
            return;
        }
        let (symbol, amount, value, cached, change) = if let Some(i) = selected {
            let t = &a.tokens()[i];
            (
                t.symbol(),
                Some(t.balance()),
                t.usd_balance(),
                t.cached_balance() || t.cached_price(),
                t.change(),
            )
        } else {
            (
                a.chain().symbol,
                a.balance(),
                a.usd_balance(),
                a.cached(),
                a.change(),
            )
        };
        let prefix = if cached { "~" } else { "" };
        let Some((balance, _)) = amount else {
            f.render_widget(
                Line::from(format!("{symbol} balance unavailable"))
                    .fg(theme.muted)
                    .centered(),
                row(y),
            );
            return;
        };
        let mut totals = Line::from(vec![
            format!("{prefix}{} ", crate::compact_balance(&balance))
                .fg(theme.text)
                .bold(),
            symbol.fg(theme.accent).bold(),
        ]);
        if totals.width() > width {
            return;
        }
        if let Some(usd) = value
            && totals.width() + 8 + usd.len() <= width
        {
            totals.push_span(separator());
            totals.push_span(format!("{prefix}{usd}").fg(theme.highlight).bold());
        }
        if let Some(change) = change {
            let color = match change.direction {
                std::cmp::Ordering::Greater => theme.holdings.gain,
                std::cmp::Ordering::Less => theme.holdings.loss,
                _ => theme.text,
            };
            let delta = format!("{} 24h", change.percent);
            if totals.width() + 7 + delta.len() <= width {
                totals.push_span(separator());
                totals.push_span(delta.fg(color));
            }
        }
        f.render_widget(totals.centered(), row(y + spare / 4));
    }

    fn report(
        &self,
        f: &mut Frame,
        inner: Rect,
        account: &Account,
        selected: Option<usize>,
        theme: &Theme,
        warning: Option<String>,
    ) {
        let network = account.chain();
        let mut lines = Vec::new();
        if let Some(warning) = warning {
            lines.push(Line::from(warning).fg(theme.highlight));
        }
        let mut field = |label: &str, value: &str| {
            let width = usize::from(inner.width);
            if label.is_empty() {
                for part in value.as_bytes().chunks(width) {
                    lines.push(
                        Line::from(String::from_utf8_lossy(part).into_owned())
                            .centered()
                            .bold(),
                    );
                }
                return;
            }
            if value.is_empty() {
                if !lines.is_empty() {
                    lines.push(Line::default());
                }
                let rule = "─".repeat(width.saturating_sub(label.chars().count() + 3));
                lines.push(Line::from(vec![
                    "◆ ".fg(theme.accent),
                    label.to_owned().fg(theme.highlight).bold(),
                    format!(" {rule}").fg(theme.panel),
                ]));
                return;
            }
            let name = label.to_owned().fg(theme.muted);
            let length = label.chars().count() + value.chars().count();
            if length + 2 <= width {
                lines.push(Line::from(vec![
                    name,
                    " ".repeat(width - length).into(),
                    value.to_owned().fg(theme.text).bold(),
                ]));
            } else {
                lines.push(Line::from(name));
                let mut chars = value.chars().peekable();
                while chars.peek().is_some() {
                    lines.push(
                        Line::from(chars.by_ref().take(width).collect::<String>()).fg(theme.text),
                    );
                }
            }
        };
        field("Account address", "");
        field("", &self.address);
        field("Identity", "");
        field("Network", network.name);
        field("Asset", network.symbol);
        let (group, wallet) = account.location();
        field("Group / wallet", &format!("{group} / {wallet}"));
        let path = account.derivation_path();
        field(
            "Source",
            if path.is_some() {
                "BIP39"
            } else {
                "Watch only"
            },
        );
        field(
            "Derivation path",
            path.unwrap_or("Unavailable for watch-only addresses"),
        );
        field("Account type", network.account_type());
        if matches!(network.slug, "xrp" | "xlm" | "ton" | "inj") {
            field("Address only", "No destination tag or memo included.");
        }
        let reading = |v: Option<(String, u64)>, cached: bool| {
            v.map_or_else(
                || "Unavailable".into(),
                |(amount, time)| {
                    format!(
                        "{}{} ({})",
                        if cached { "~" } else { "" },
                        amount,
                        crate::age(time)
                    )
                },
            )
        };
        field("Holdings", "");
        field(
            &format!("Balance · {}", network.symbol),
            &reading(account.balance(), account.cached_balance()),
        );
        field(
            "USD value",
            account.usd_balance().as_deref().unwrap_or("Unavailable"),
        );
        field(
            "Unit price (USD)",
            &reading(account.price(), account.cached_price()),
        );
        if let Some(change) = account.change() {
            field(
                "24h change",
                &format!(
                    "{}  {}",
                    change.percent,
                    change.usd.as_deref().unwrap_or("")
                ),
            );
        }
        if !account.stake_id().is_empty() {
            let (label, provider) = network.stake_link().unwrap();
            field(label, account.stake_id());
            field("Staking provider", provider);
        }
        if account.show_stake() {
            let label = match network.slug {
                "ada" | "dot" => "Staked · included in balance",
                "tao" => "Staked · estimated TAO",
                "sui" => "Staked · principal",
                _ => "Staked",
            };
            if account.stake_zero() {
                field(label, "0");
            } else {
                field(label, &reading(account.staked(), account.stake_cached()));
            }
            if let Some(delta) = account.stake_change().and_then(|change| change.usd) {
                field("Staked 24h change", &delta);
            }
            if account.stake_failed() {
                field("Staking status", "Refresh failed");
            }
        }
        field("Providers", "");
        if network.slug == "xmr" {
            use mnyawa_wallet::watch::vault::monero::ScanStatus;
            field(
                "Monero scan",
                match account.monero_status() {
                    ScanStatus::Idle => "Idle",
                    ScanStatus::Active => "Scanning",
                    ScanStatus::Paused => "Paused",
                    ScanStatus::Complete => "Complete",
                    ScanStatus::Failed(e) => e,
                },
            );
        } else {
            field("Balance providers", &network.balance_hosts());
        }
        field("Price providers", &network.price_host());
        if !account.tokens().is_empty() {
            if network.slug == "near" {
                field("Token balances", network.token_providers().0);
            }
            if network.slug == "hypercore" {
                field("Spot and Earn", network.host);
                field("Valuation", "USDC estimates · gross assets before debt");
            } else {
                field("Token prices", "coins.llama.fi");
            }
        }
        for (i, t) in account.tokens().iter().enumerate() {
            let mark = if Some(i) == selected {
                "Selected token"
            } else {
                "Token"
            };
            if let Some(kind) = t.hyper_kind() {
                let prefix = if Some(i) == selected {
                    "Selected · "
                } else {
                    ""
                };
                field(&format!("{prefix}{kind} · {}", t.symbol()), "");
                field("HyperCore ID", t.id());
                if t.included() {
                    field("Portfolio margin", "Already included in spot");
                }
            } else {
                field(&format!("{mark} · {}", t.symbol()), "");
                field("Token standard", super::tokens::standard(network.slug));
                field(
                    if network.slug == "sol" {
                        "Mint"
                    } else {
                        "Contract"
                    },
                    t.id(),
                );
                field("Decimals", &t.decimals().to_string());
            }
            field("Balance", &reading(Some(t.balance()), t.cached_balance()));
            field("Unit price (USD)", &reading(t.price(), t.cached_price()));
            field(
                "USD value",
                t.usd_balance().as_deref().unwrap_or("Unavailable"),
            );
        }
        let start = self
            .offset
            .get()
            .min(lines.len().saturating_sub(inner.height as usize));
        self.offset.set(start);
        let visible = lines
            .into_iter()
            .skip(start)
            .take(inner.height.into())
            .collect::<Vec<_>>();
        f.render_widget(Paragraph::new(visible), inner);
    }
}

// Each cell holds two vertical modules. The border is part of the light surface.
fn draw_qr(f: &mut Frame, qr: &QrCode, area: Rect, columns: u16, margin: usize, theme: &Theme) {
    let side = qr.width();
    let dark = |x: usize, y: usize| {
        let interior = margin..side + margin;
        interior.contains(&x) && interior.contains(&y) && qr[(x - margin, y - margin)] == Dark
    };
    let (ink, surface) = theme.qr;
    for row in 0..area.height {
        for col in 0..area.width {
            let cell = &mut f.buffer_mut()[(area.x + col, area.y + row)];
            let x = usize::from(col / columns);
            let y = usize::from(row) * 2;
            let glyph = match (dark(x, y), dark(x, y + 1)) {
                (true, true) => "█",
                (true, false) => "▀",
                (false, true) => "▄",
                (false, false) => " ",
            };
            cell.set_symbol(glyph).set_fg(ink).set_bg(surface);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        NETWORKS, Profile,
        tui::{Action, App, tests::render},
    };
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn details_use_saved_public_path_without_unlocking() {
        let dir = tempfile::tempdir().unwrap();
        let address = format!("0x{}", "ab".repeat(20));
        let path = "m/44'/60'/0'/0/7";
        let data = format!(
            r#"{{"version":3,"accounts":[{{
            "group":"Main","wallet":"Test","network":"eth","address":"{address}",
            "origin":{{"path":"{path}","salt":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}}
        }}]}}"#
        );
        std::fs::write(dir.path().join("watch.json"), &data).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        assert!(matches!(app.key(Key::Enter, &mut p), Action::Stay));
        let screen = render(&app, &p, 80, 24);
        for s in [
            "Ethereum",
            "Account details",
            &address,
            "BIP39",
            path,
            "[c] Copy address",
            "Main / Test",
        ] {
            assert!(screen.contains(s), "missing {s}");
        }
        for _ in 0..2 {
            let screen = render(&app, &p, 80, 24);
            let rows: Vec<String> = screen
                .chars()
                .collect::<Vec<_>>()
                .chunks(80)
                .map(|row| row.iter().collect())
                .collect();
            assert!(rows[2].contains("Main / Test") && rows[2].contains(path));
            assert!(
                rows[3..20]
                    .iter()
                    .all(|line| !line.chars().any(char::is_alphanumeric))
            );
            assert!(rows[21].contains(&address));
            assert!(rows[22].contains("ETH balance unavailable"));
            app.key(Key::Char('w'), &mut p);
        }
        assert!(matches!(
            app.key(Key::Char('c'), &mut p),
            Action::CopyAddress
        ));
        app.details.as_mut().unwrap().copy(|s| {
            assert_eq!(s, address);
            Ok(())
        });
        assert!(render(&app, &p, 80, 24).contains("Address copied"));
        app.details
            .as_mut()
            .unwrap()
            .copy(|_| Err("Clipboard unavailable"));
        assert!(render(&app, &p, 80, 24).contains("Clipboard unavailable"));
        app.key(Key::Esc, &mut p);
        assert!(app.details.is_none());
        assert_eq!(
            std::fs::read_to_string(dir.path().join("watch.json")).unwrap(),
            data
        );
    }

    #[test]
    fn details_qr_contains_every_address_module_and_clear_margin() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let address = format!("0x{}", "ef".repeat(20));
        p.import(
            NETWORKS.iter().find(|n| n.slug == "eth").unwrap(),
            address.clone(),
        )
        .unwrap();
        let mut app = App::default();
        app.key(Key::Enter, &mut p);
        let qr = QrCode::with_error_correction_level(address, EcLevel::L).unwrap();
        for margin in [2, 4] {
            let side = qr.width() + 2 * margin;
            for (index, theme) in crate::tui::THEMES.iter().enumerate() {
                app.theme = index;
                let (ink, surface) = theme.qr;
                assert_ne!(ink, surface);
                for (width, height) in [(50, 21), (80, 24), (130, 40)] {
                    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                    terminal.draw(|f| app.draw(f, &p)).unwrap();
                    let buffer = terminal.backend().buffer();
                    let start = (height as usize - side.div_ceil(2)) / 2 * width as usize
                        + (width as usize - side) / 2;
                    for y in 0..side {
                        for x in 0..side {
                            let cell = &buffer.content[start + y / 2 * usize::from(width) + x];
                            assert_eq!(cell.bg, surface);
                            assert_eq!(cell.fg, ink);
                            let dark = match cell.symbol() {
                                "█" => true,
                                "▀" => y % 2 == 0,
                                "▄" => y % 2 == 1,
                                " " => false,
                                _ => panic!("unexpected module"),
                            };
                            let interior = (margin..side - margin).contains(&x)
                                && (margin..side - margin).contains(&y);
                            assert_eq!(dark, interior && qr[(x - margin, y - margin)] == Dark);
                        }
                    }
                }
            }
            app.key(Key::Char('b'), &mut p);
        }
        app.key(Key::Tab, &mut p);
        let narrow = render(&app, &p, 50, 21);
        assert!(
            narrow.contains("Watch only")
                && narrow.contains("Unavailable for watch-only addresses")
        );
    }

    #[test]
    fn wide_qr_duplicates_each_column_without_changing_height() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let address = format!("0x{}", "12".repeat(20));
        p.import(
            NETWORKS.iter().find(|n| n.slug == "eth").unwrap(),
            address.clone(),
        )
        .unwrap();
        let mut app = App::default();
        app.key(Key::Enter, &mut p);
        assert!(render(&app, &p, 80, 24).contains("[w] 2× QR"));
        let side = QrCode::with_error_correction_level(address, EcLevel::L)
            .unwrap()
            .width()
            + 4;
        let rows = side.div_ceil(2);
        for (width, height) in [(side * 2, 21), (80, 24), (130, 40)] {
            let mut terminal =
                Terminal::new(TestBackend::new(width as u16, height as u16)).unwrap();
            terminal.draw(|f| app.draw(f, &p)).unwrap();
            let compact = terminal.backend().buffer().clone();
            app.key(Key::Char('w'), &mut p);
            assert!(render(&app, &p, 50, 21).contains(&format!("QR needs {} × 21", side * 2)));
            terminal.draw(|f| app.draw(f, &p)).unwrap();
            let wide = terminal.backend().buffer();
            for y in 0..rows {
                let row = ((height - rows) / 2 + y) * width;
                for x in 0..side {
                    let original = &compact.content[row + (width - side) / 2 + x];
                    let start = row + (width - 2 * side) / 2 + 2 * x;
                    assert_eq!(&wide.content[start], original);
                    assert_eq!(&wide.content[start + 1], original);
                }
            }
            app.key(Key::Char('w'), &mut p);
            assert!(render(&app, &p, 80, 24).contains("[w] 2× QR"));
        }
    }

    #[test]
    fn details_long_qr_uses_entire_height_when_needed() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        p.import(
            NETWORKS.iter().find(|n| n.slug == "near").unwrap(),
            "ab".repeat(32),
        )
        .unwrap();
        let mut app = App::default();
        app.key(Key::Enter, &mut p);
        assert!(render(&app, &p, 50, 21).contains("[b] Border"));
        app.key(Key::Char('b'), &mut p);
        let small = render(&app, &p, 50, 21);
        assert!(small.contains("[Tab] QR") && small.contains("[Esc] Back"));
        app.key(Key::Tab, &mut p);
        assert!(render(&app, &p, 50, 21).contains('▀'));
        app.key(Key::Tab, &mut p);
        assert!(render(&app, &p, 100, 32).contains('▀'));
        app.details.as_mut().unwrap().qr = Some(QrCode::new("ab".repeat(60)).unwrap());
        let small = render(&app, &p, 50, 21);
        assert!(small.contains("QR needs") && !small.contains('▀'));
    }
}

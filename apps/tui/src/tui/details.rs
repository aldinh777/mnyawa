use super::{
    Key, Result,
    theme::Theme,
    view::{asset_providers, change_color},
};
use crate::Account;
use mnyawa_wallet::watch::vault::monero::ScanStatus;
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
    pub receiving: bool,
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
            receiving: false,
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
        if self.receiving {
            if matches!(k, Key::Esc | Key::Tab | Key::Char('q')) {
                self.receiving = false;
            }
            return;
        }
        let offset = self.offset.get();
        self.offset.set(match k {
            Key::Enter | Key::Tab => {
                self.receiving = true;
                offset
            }
            Key::Home => 0,
            Key::End => usize::MAX,
            Key::Up => offset.saturating_sub(1),
            Key::Down => offset.saturating_add(1),
            Key::PageUp => offset.saturating_sub(8),
            Key::PageDown => offset.saturating_add(8),
            _ => offset,
        });
    }

    pub fn draw(
        &self,
        f: &mut Frame,
        account: &Account,
        selected: Option<usize>,
        theme: &Theme,
        notice: &str,
    ) {
        if !self.receiving {
            self.asset(f, account, selected, theme, notice);
            return;
        }
        let area = f.area();
        let network = account.chain();
        let symbol = selected.map_or(network.symbol, |i| account.tokens()[i].symbol());
        let header = Rect::new(0, 0, area.width, 1);
        let footer = Rect::new(0, area.height - 1, area.width, 1);
        let title = Line::from(vec![
            " Receive ".bg(theme.accent).fg(theme.background).bold(),
            format!("  {symbol}  ·  {}", network.name)
                .fg(theme.text)
                .bold(),
        ]);
        f.render_widget(Block::new().bg(theme.panel), header);
        f.render_widget(title.centered(), header);
        let mut warning = Some("QR unavailable. Copy the address instead.".to_owned());
        if let Some(qr) = &self.qr {
            let w = qr.width() as u16 + 2 * QR_MARGIN as u16;
            let h = w.div_ceil(2);
            if w > area.width || h > area.height {
                warning = Some(format!("QR needs {} × {} or larger", w.max(50), h.max(21)));
            } else {
                let rect = Rect::new((area.width - w) / 2, (area.height - h) / 2, w, h);
                draw_qr(f, qr, rect, theme);
                if h > area.height - 2 {
                    if let Some(message) = self.message {
                        f.render_widget(Block::new().bg(theme.background), area);
                        f.render_widget(
                            Line::from(message).fg(theme.highlight).centered(),
                            Rect::new(0, area.height / 2, area.width, 1),
                        );
                        f.render_widget(Line::from("[Esc] Back").centered(), footer);
                    }
                    return;
                }
                warning = None;
                self.overview(f, rect, account, selected, theme);
            }
        }
        if let Some(warning) = warning {
            let mut lines = vec![Line::from(warning).fg(theme.pending), Line::default()];
            lines.extend(parts(&self.address, usize::from(area.width) - 4));
            f.render_widget(
                Paragraph::new(lines).centered(),
                Rect::new(2, area.height / 3, area.width - 4, area.height / 2),
            );
        }
        let bar = "[c] Copy address   [Esc] Back";
        f.render_widget(Block::new().bg(theme.panel), footer);
        f.render_widget(
            Line::from(self.message.unwrap_or(bar))
                .fg(theme.highlight)
                .centered(),
            footer,
        );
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
                t.balance(),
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

    fn asset(
        &self,
        f: &mut Frame,
        a: &Account,
        selected: Option<usize>,
        theme: &Theme,
        notice: &str,
    ) {
        let area = f.area();
        let width = area.width.min(92) - 4;
        let x = (area.width - width) / 2;
        let row = |y| Rect::new(x, y, width, 1);
        let cols = usize::from(width);
        let n = a.chain();
        let token = selected.map(|i| &a.tokens()[i]);
        let kind = token.and_then(|t| t.hyper_kind());
        let (symbol, balance, price, worth, change, balance_status, price_status) =
            if let Some(t) = token {
                (
                    t.symbol(),
                    t.balance(),
                    t.price(),
                    t.usd_balance(),
                    t.change(),
                    t.balance_status,
                    t.price_status,
                )
            } else {
                (
                    n.symbol,
                    a.balance(),
                    a.price()
                        .zip(a.unit_price())
                        .map(|((_, time), v)| (v, time)),
                    a.usd_balance(),
                    a.change(),
                    a.balance_status,
                    a.price_status,
                )
            };
        let title = if kind.is_some() {
            "Position details"
        } else if token.is_some() {
            "Token details"
        } else {
            "Asset details"
        };
        f.render_widget(Line::from(title).bold().fg(theme.text), row(0));
        f.render_widget(
            Line::from("[Esc] Close")
                .right_aligned()
                .fg(theme.highlight),
            row(0),
        );
        let wallet = a.location().1;
        let mut lines = Vec::new();
        if area.height >= 28 {
            lines.push(Line::default());
        }
        let refresh = if n.slug == "xmr" {
            "[r] Refresh price"
        } else {
            "[r] Refresh"
        };
        let badge = format!(" {symbol} ");
        let spacing = cols.saturating_sub(badge.len() + refresh.len());
        lines.push(
            Line::from(vec![
                badge.bg(theme.accent).fg(theme.background).bold(),
                " ".repeat(spacing).into(),
                refresh.fg(theme.highlight).bold(),
            ])
            .bg(theme.panel),
        );
        lines.push(
            Line::from(format!(" {}  ·  {wallet}", n.name))
                .fg(theme.text)
                .bg(theme.panel),
        );
        if area.height >= 24 {
            lines.push(Line::default().bg(theme.panel));
        }
        let amount = balance.as_ref().map_or_else(
            || "Balance unavailable".into(),
            |(v, _)| format!("{} {symbol}", quantity(v)),
        );
        lines.extend(
            parts(&amount, cols).map(|l| l.bold().fg(theme.text).bg(theme.panel).centered()),
        );
        let value = worth.unwrap_or_else(|| "Value unavailable".into());
        lines.extend(
            parts(&value, cols).map(|l| l.fg(theme.highlight).bg(theme.panel).bold().centered()),
        );
        if let Some(line) = reading_age(&balance, balance_status.success(), theme) {
            lines.push(line.centered().bg(theme.panel));
        }
        if area.height >= 24 {
            lines.push(Line::default().bg(theme.panel));
        }
        if area.height >= 28 {
            lines.push(Line::default());
        }
        let mut metrics = Vec::new();
        let mut market = Line::from(vec![
            "Unit price  ".fg(theme.muted),
            price
                .as_ref()
                .map_or("Unavailable", |v| &v.0)
                .to_owned()
                .fg(theme.text)
                .bold(),
        ]);
        if let Some(delta) = change {
            let label = format!(
                "  {}{}  24h",
                delta.percent,
                delta.usd.map_or_else(String::new, |v| format!("  {v}"))
            );
            if market.width() + label.len() > cols {
                metrics.push(market);
                market = Line::default();
            }
            let tint = change_color(delta.direction, false, theme);
            if label.len() > cols {
                metrics.extend(parts(&label, cols).map(|line| line.fg(tint).bold()));
            } else {
                market.push_span(label.fg(tint).bold());
            }
        }
        metrics.push(market);
        metrics.extend(reading_age(&price, price_status.success(), theme));
        let staking = if token.is_none() {
            stake_lines(a, cols, theme)
        } else {
            vec![]
        };
        lines.extend(metric_rows(metrics, staking, cols, theme));
        lines.extend(account_lines(a, selected, cols, area.height >= 28, theme));
        lines.push(Line::default());
        lines.push(Line::from("Network providers").fg(theme.highlight).bold());
        lines.extend(asset_providers(a, selected, cols, theme));
        let height = usize::from(area.height) - 3;
        let end = lines.len().saturating_sub(height);
        let start = self.offset.get().min(end);
        self.offset.set(start);
        for (i, line) in lines.into_iter().skip(start).take(height).enumerate() {
            f.render_widget(line, row(i as u16 + 1));
        }
        let mut footer = Line::default();
        if end > 0 {
            footer.push_span(
                format!(
                    "[↑↓] Scroll {}/{}   [Home] Top   [End] Bottom",
                    start + 1,
                    end + 1
                )
                .fg(theme.muted),
            );
        }
        if let Some(message) = self
            .message
            .or_else(|| (!notice.is_empty()).then_some(notice))
        {
            footer = Line::from(message).fg(theme.highlight);
        }
        f.render_widget(footer.centered(), row(area.height - 1));
    }
}

fn reading_age(
    value: &Option<(String, u64)>,
    ok: Option<bool>,
    theme: &Theme,
) -> Option<Line<'static>> {
    let stamp = value.as_ref().map(|(_, t)| crate::age(*t));
    let text = match (ok, stamp) {
        (Some(false), Some(time)) => format!("Refresh failed · cached {time}"),
        (Some(false), None) => "Refresh failed".into(),
        (None, Some(time)) => format!("Cached  {time}"),
        (_, time) => time?,
    };
    Some(Line::from(text).fg(if ok == Some(false) {
        theme.failure
    } else {
        theme.muted
    }))
}

fn stake_lines(a: &Account, cols: usize, theme: &Theme) -> Vec<Line<'static>> {
    let n = a.chain();
    let symbol = n.symbol;
    let mut staking = Vec::new();
    if a.show_stake() {
        let label = if n.stake_in_balance() {
            "Staked · included"
        } else if n.slug == "tao" {
            "Staked · estimated"
        } else if n.slug == "sui" {
            "Staked · principal"
        } else {
            "Staked"
        };
        let stake = a.staked();
        let amount = stake
            .as_ref()
            .map_or(if a.stake_zero() { "0" } else { "Unavailable" }, |v| {
                quantity(&v.0)
            });
        staking.push(Line::from(label).fg(theme.holdings.staked).bold());
        staking.extend(
            parts(
                &format!("{amount} {symbol}  {}", a.stake_usd().unwrap_or_default()),
                cols,
            )
            .map(|line| line.fg(theme.holdings.staked)),
        );
        if let Some(delta) = a.stake_change()
            && let Some(usd) = delta.usd
        {
            staking.push(Line::from(format!("{usd}  24h")).fg(change_color(
                delta.direction,
                false,
                theme,
            )));
        }
        staking.extend(reading_age(&stake, a.stake_status(), theme));
    }
    staking
}

fn account_lines(
    a: &Account,
    selected: Option<usize>,
    cols: usize,
    spacious: bool,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let (group, wallet) = a.location();
    let n = a.chain();
    let token = selected.map(|i| &a.tokens()[i]);
    let kind = token.and_then(|t| t.hyper_kind());
    let mut lines = Vec::new();
    lines.push(Line::default());
    lines.push(
        Line::from(vec![
            "Send".fg(theme.muted).crossed_out(),
            "     ".into(),
            " [Enter] Receive "
                .bg(theme.highlight)
                .fg(theme.background)
                .bold(),
            "     ".into(),
            "Stake".fg(theme.muted).crossed_out(),
        ])
        .centered(),
    );
    let mut actions = Line::default();
    if n.supports_tokens() {
        actions.push_span("[a] Add token     ".fg(theme.highlight));
    }
    if kind.is_none() && a.monero_status() != ScanStatus::Active {
        actions.push_span(
            if token.is_some() {
                "[d] Remove token"
            } else {
                "[d] Remove account"
            }
            .fg(theme.danger),
        );
    }
    lines.push(actions.centered());
    lines.push(Line::default());
    lines.push(
        Line::from("Account address    [c] Copy address")
            .fg(theme.highlight)
            .bold(),
    );
    lines.extend(parts(a.address(), cols));
    if matches!(n.slug, "xrp" | "xlm" | "ton" | "inj") {
        lines.push(Line::from("Address only · no tag or memo included").fg(theme.pending));
    }
    if let Some(t) = token {
        if let Some(kind) = kind {
            lines.push(Line::from(format!("HyperCore · {kind} · {}", t.id())).fg(theme.highlight));
            if t.included() {
                lines.push(Line::from("Already included in Spot").fg(theme.muted));
            }
            lines.push(Line::from("Automatic · refreshes with the account").fg(theme.muted));
        } else {
            let label = if n.slug == "sol" { "Mint" } else { "Contract" };
            lines.push(
                Line::from(format!(
                    "{label}    [C] Copy {}",
                    label.to_ascii_lowercase()
                ))
                .fg(theme.highlight)
                .bold(),
            );
            lines.extend(parts(t.id(), cols));
            lines.push(
                Line::from(format!(
                    "Token standard  {}  ·  {} decimals",
                    super::tokens::standard(n.slug),
                    t.decimals()
                ))
                .fg(theme.muted),
            );
        }
    }
    if spacious {
        lines.push(Line::default());
    }
    lines.push(Line::from(format!("{group} / {wallet}")).fg(theme.muted));
    if let Some(path) = a.derivation_path() {
        lines.push(Line::from("BIP39 · Derivation path").fg(theme.highlight));
        lines.extend(parts(path, cols));
    } else {
        lines.push(Line::from("Watch only · No derivation path").fg(theme.muted));
    }
    lines.push(Line::from(format!("Account type  {}", n.account_type())).fg(theme.muted));
    if let Some(contract) = a.candidate().and_then(|c| c.contract()) {
        lines.push(Line::from(format!("Wallet contract  {}", contract.label())).fg(theme.text));
    }
    if token.is_none() {
        if let Some((label, provider)) = n.stake_link() {
            lines.push(Line::from("[s] Staking link").fg(theme.highlight));
            if !a.stake_id().is_empty() {
                lines.push(Line::from(format!("{label} · {provider}")).fg(theme.muted));
                lines.extend(parts(a.stake_id(), cols));
            }
        }
        if a.can_find_names() {
            lines.push(Line::from("[n] Check linked names").fg(theme.highlight));
        }
        if n.slug == "xmr" {
            lines.push(
                Line::from(match a.monero_status() {
                    ScanStatus::Active => "[s] View scan",
                    ScanStatus::Failed(_) => "[m] Scan failed · Retry",
                    ScanStatus::Paused => "[m] Resume scan",
                    ScanStatus::Complete => "[m] Scan again",
                    ScanStatus::Idle => "[m] Start scan",
                })
                .fg(theme.highlight),
            );
            lines.push(Line::from("Refresh updates the price only").fg(theme.muted));
        }
    }
    lines
}

fn quantity(amount: &str) -> &str {
    if amount.contains('.') {
        amount.trim_end_matches('0').trim_end_matches('.')
    } else {
        amount
    }
}

// Keep every digit on narrow screens by stacking the two metrics when necessary.
fn metric_rows(
    mut market: Vec<Line<'static>>,
    stake: Vec<Line<'static>>,
    width: usize,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let split = width / 2;
    if stake.is_empty()
        || market
            .iter()
            .chain(&stake)
            .any(|line| line.width() + 2 > split)
    {
        market.extend(stake);
        return market;
    }
    market.resize(market.len().max(stake.len()), Line::default());
    for (left, right) in market.iter_mut().zip(stake) {
        let padding = split - left.width() - 1;
        let left_style = left.style;
        left.style = Default::default();
        for span in &mut left.spans {
            span.style = left_style.patch(span.style);
        }
        left.push_span(" ".repeat(padding));
        left.push_span("│ ".fg(theme.accent));
        for mut span in right.spans {
            span.style = right.style.patch(span.style);
            left.push_span(span);
        }
    }
    market
}

fn parts(value: &str, width: usize) -> impl Iterator<Item = Line<'static>> + '_ {
    value
        .as_bytes()
        .chunks(width)
        .map(|part| Line::from(String::from_utf8_lossy(part).into_owned()))
}

const QR_MARGIN: usize = 2;

// Each cell holds two vertical modules. The border is part of the light surface.
fn draw_qr(f: &mut Frame, qr: &QrCode, area: Rect, theme: &Theme) {
    let margin = QR_MARGIN;
    let side = qr.width();
    let dark = |x: usize, y: usize| {
        let interior = margin..side + margin;
        interior.contains(&x) && interior.contains(&y) && qr[(x - margin, y - margin)] == Dark
    };
    let (ink, surface) = theme.qr;
    for row in 0..area.height {
        for col in 0..area.width {
            let cell = &mut f.buffer_mut()[(area.x + col, area.y + row)];
            let x = usize::from(col);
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
    fn details_show_only_the_selected_holding_and_its_actions() {
        let dir = tempfile::tempdir().unwrap();
        let fixture=br#"{"version":15,"accounts":[{"group":"Main","wallet":"Sample","network":"near","address":"sample.near",
          "balance":{"value":"123456000000000000000000000","time":1},"price":{"value":"2000000000000","time":1},
          "stake":{"balance":{"value":"10250000000000000000000000","time":1}},
          "tokens":[{"id":"sample.ft.near","symbol":"DEMO","decimals":6,"balance":{"value":"7654321","time":1},"price":{"value":"1000000000000","time":1}}]}]}"#;
        std::fs::write(dir.path().join("watch.json"), fixture).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Enter, &mut p);
        let native = render(&app, &p, 50, 21);
        for label in [
            "123.456",
            "Staked",
            "10.25",
            "[d] Remove account",
            "[Enter] Receive",
            "[r] Refresh",
        ] {
            assert!(native.contains(label), "missing {label}");
        }
        assert!(!native.contains("DEMO"));
        let wide = render(&app, &p, 100, 32);
        assert_eq!(
            wide[..wide.find("Unit price").unwrap()].chars().count() / 100,
            wide[..wide.find("Staked").unwrap()].chars().count() / 100
        );
        assert!(wide.contains("10.25 NEAR"));
        assert_eq!(quantity("0.000000000000001000"), "0.000000000000001");
        assert_eq!(quantity("1000"), "1000");
        app.key(Key::Esc, &mut p);
        app.key(Key::Down, &mut p);
        app.key(Key::Enter, &mut p);
        let page = render(&app, &p, 80, 24);
        for label in [
            "7.654321 DEMO",
            "$7.65",
            "[C] Copy contract",
            "sample.ft.near",
            "sample.near",
            "NEP-141",
        ] {
            assert!(page.contains(label), "missing {label}");
        }
        assert!(!page.contains("Staked") && !page.contains("123.456"));
        assert!(matches!(
            app.key(Key::Char('r'), &mut p),
            Action::FetchSelected
        ));
        assert!(
            matches!(app.key(Key::Char('C'),&mut p), Action::CopyToken(id) if id=="sample.ft.near")
        );
        assert!(render(&app, &p, 90, 40).contains("free.rpc.fastnear.com"));
        app.key(Key::End, &mut p);
        let providers = render(&app, &p, 50, 21);
        assert!(
            providers.contains("free.rpc.fastnear.com") && providers.contains("coins.llama.fi")
        );
        app.key(Key::Enter, &mut p);
        app.key(Key::Esc, &mut p);
        assert_eq!(providers, render(&app, &p, 50, 21));
        app.key(Key::Char('d'), &mut p);
        app.key(Key::Char('y'), &mut p);
        assert!(p.accounts()[0].tokens().is_empty() && app.details.is_none());
    }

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
            "Asset details",
            &address,
            "BIP39",
            path,
            "[c] Copy address",
            "Main / Test",
        ] {
            assert!(screen.contains(s), "missing {s}");
        }
        assert!(!screen.contains('▀'));
        assert!(screen.contains("[Enter] Receive"));
        let full = render(&app, &p, 80, 40);
        assert!(full.contains("Network providers") && full.contains("coins.llama.fi"));
        assert!(!full.contains("[p]"));
        app.key(Key::End, &mut p);
        assert!(render(&app, &p, 50, 21).contains("coins.llama.fi"));
        app.key(Key::Home, &mut p);
        assert!(matches!(
            app.key(Key::Char('r'), &mut p),
            Action::FetchSelected
        ));
        app.key(Key::Char('d'), &mut p);
        assert_eq!(app.screen, crate::tui::Screen::Delete);
        app.key(Key::Esc, &mut p);
        assert!(render(&app, &p, 50, 21).contains("Asset details"));
        app.key(Key::Enter, &mut p);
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
        assert!(render(&app, &p, 80, 24).contains("Asset details"));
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
        app.key(Key::Enter, &mut p);
        let qr = QrCode::with_error_correction_level(address, EcLevel::L).unwrap();
        let margin = 2;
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
        app.key(Key::Tab, &mut p);
        let narrow = render(&app, &p, 50, 21);
        assert!(narrow.contains("Watch only") && narrow.contains("No derivation path"));
    }

    #[test]
    fn receive_only_offers_copy_and_back() {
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
        app.key(Key::Enter, &mut p);
        for (width, height) in [(50, 21), (80, 24), (130, 40)] {
            let screen = render(&app, &p, width, height);
            assert!(screen.contains("[c] Copy address") && screen.contains("[Esc] Back"));
            assert!(!screen.contains("[w]") && !screen.contains("[b]"));
            for key in ['w', 'b'] {
                app.key(Key::Char(key), &mut p);
                assert_eq!(render(&app, &p, width, height), screen);
            }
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
        app.key(Key::Enter, &mut p);
        app.details.as_mut().unwrap().qr =
            Some(QrCode::with_error_correction_level("ab".repeat(45), EcLevel::L).unwrap());
        let small = render(&app, &p, 50, 21);
        assert!(small.contains('▀') && !small.contains("[Esc] Back"));
        app.key(Key::Esc, &mut p);
        assert!(render(&app, &p, 50, 21).contains("Asset details"));
        app.key(Key::Tab, &mut p);
        assert!(render(&app, &p, 100, 32).contains('▀'));
        app.details.as_mut().unwrap().qr = Some(QrCode::new("ab".repeat(60)).unwrap());
        let small = render(&app, &p, 50, 21);
        assert!(small.contains("QR needs") && !small.contains('▀'));
    }
}

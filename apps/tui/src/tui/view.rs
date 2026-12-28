use super::theme::{THEMES, Theme};
use super::{App, NAME_LIMIT, Profile, Screen, WATCH_ONLY, destinations};
use mnyawa_wallet::watch::LookupStatus;
use ratatui::{
    Frame,
    layout::{Constraint::*, Layout, Rect},
    style::{Color, Stylize},
    text::{Line, Text},
    widgets::{
        Block, Borders, Cell, List, ListState, Padding, Paragraph, Row, Table, TableState, Wrap,
    },
};
use std::cmp::Ordering;

pub fn fits(w: u16, h: u16) -> bool {
    w >= 50 && h >= 21
}

fn shortcuts(screen: Screen, empty: bool, width: usize, theme: &Theme) -> Vec<Line<'static>> {
    let actions: &[(&str, &str)] = match screen {
        Screen::Home if empty => &[
            ("Enter", "Create"),
            ("i", "Import"),
            ("t", "Themes"),
            ("q", "Quit"),
        ],
        Screen::Home => &[
            ("g", "Groups"),
            ("e", "Edit Group"),
            ("w", "Wallets"),
            ("n", "New Wallet"),
            ("↑↓", "Account"),
            ("i", "Add"),
            ("d", "Delete Account"),
            ("r", "Refresh Wallet"),
            ("t", "Theme"),
            ("q", "Quit"),
        ],
        Screen::Themes => &[("↑↓", "Preview"), ("Enter", "Save"), ("Esc", "Cancel")],
        Screen::Wallets | Screen::Groups => &[("↑↓", "Select"), ("Enter", "Open"), ("Esc", "Back")],
        Screen::RenameGroup => &[("Enter", "Save"), ("Ctrl+U", "Clear"), ("Esc", "Cancel")],
        Screen::Group | Screen::Wallet => {
            &[("Enter", "Continue"), ("Ctrl+U", "Clear"), ("Esc", "Back")]
        }
        Screen::Source => &[("Enter", "Choose Network"), ("Esc", "Back")],
        Screen::Networks => &[("↑↓", "Select"), ("Enter", "Choose"), ("Esc", "Back")],
        Screen::Address => &[("Enter", "Review"), ("Ctrl+U", "Clear"), ("Esc", "Back")],
        Screen::Delete => &[
            ("y", "Delete Account"),
            ("Esc", "Cancel"),
            ("Enter", "Cancel"),
        ],
        Screen::Review => &[("y", "Save & Fetch"), ("Esc", "Back")],
    };
    let mut lines = vec![];
    let mut line = Line::default();
    for (key, action) in actions {
        let key = format!("[{key}]").fg(theme.highlight).bold();
        let label = format!(" {action}").fg(theme.text);
        if line.width() > 0 {
            if line.width() + 2 + key.width() + label.width() > width {
                lines.push(line);
                line = Line::default();
            } else {
                line.push_span("  ");
            }
        }
        line.push_span(key);
        line.push_span(label);
    }
    lines.push(line);
    lines
}

fn list(f: &mut Frame, area: Rect, items: Vec<String>, index: usize, theme: &Theme) {
    let widget = List::new(items).highlight_symbol(" › ").highlight_style(
        ratatui::style::Style::default()
            .bg(theme.highlight)
            .fg(theme.background)
            .bold(),
    );
    f.render_stateful_widget(
        widget,
        area,
        &mut ListState::default().with_selected(Some(index)),
    );
}
fn number(value: String, width: usize) -> Text<'static> {
    let lines = value
        .as_bytes()
        .chunks(width)
        .map(|part| Line::from(std::str::from_utf8(part).expect("ASCII decimal").to_owned()))
        .collect::<Vec<_>>();
    Text::from(lines).right_aligned()
}

fn status_color(state: Option<bool>, theme: &Theme) -> Color {
    match state {
        Some(true) => theme.success,
        Some(false) => theme.failure,
        None => theme.muted,
    }
}

fn change_color(direction: Ordering, selected: bool, theme: &Theme) -> Color {
    match direction {
        Ordering::Equal => {
            if selected {
                theme.background
            } else {
                theme.muted
            }
        }
        Ordering::Greater => status_color_on_row(true, selected, theme),
        Ordering::Less => status_color_on_row(false, selected, theme),
    }
}

fn status_color_on_row(ok: bool, selected: bool, theme: &Theme) -> Color {
    if !selected {
        return status_color(Some(ok), theme);
    }
    if ok {
        theme.selected_success
    } else {
        theme.selected_failure
    }
}

fn reading(
    value: String,
    width: u16,
    status: LookupStatus,
    change: Option<(&str, Ordering)>,
    selected: bool,
    theme: &Theme,
) -> Text<'static> {
    let mark_width = if status.success().is_some() { 2 } else { 0 };
    let width = usize::from(width);
    let mut text = number(
        value,
        if change.is_some() {
            width
        } else {
            width - mark_width
        },
    );
    if let Some((delta, direction)) = change {
        let label = format!("({delta})");
        let color = change_color(direction, selected, theme);
        let last = text.lines.last_mut().unwrap();
        if last.width() + label.len() + 1 + mark_width <= width {
            last.push_span(format!(" {label}").fg(color));
        } else {
            let extra = number(label, width - mark_width);
            text.lines
                .extend(extra.lines.into_iter().map(|line| line.fg(color)));
        }
    }
    if let Some(ok) = status.success() {
        let mark = if ok { " ✓" } else { " ✗" };
        text.lines
            .last_mut()
            .unwrap()
            .push_span(mark.fg(status_color_on_row(ok, selected, theme)).bold());
    }
    text
}

fn provider_lines(
    label: &str,
    hosts: (&str, Option<&str>),
    status: LookupStatus,
    width: usize,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let mut lines = vec![];
    let mut line = Line::from(format!("{label:<9}").fg(theme.highlight));
    for (host, state) in [(Some(hosts.0), status.primary), (hosts.1, status.backup)] {
        let Some(host) = host else { continue };
        let badge = format!("[{host}]");
        if line.width() + badge.len() + usize::from(line.width() > 9) > width {
            lines.push(line);
            line = Line::from(if badge.len() <= width - 9 {
                "         "
            } else {
                ""
            });
        } else if line.width() > 9 {
            line.push_span(" ");
        }
        for (i, part) in badge.as_bytes().chunks(width).enumerate() {
            if i > 0 {
                lines.push(line);
                line = Line::default();
            }
            line.push_span(
                std::str::from_utf8(part)
                    .expect("ASCII provider")
                    .to_owned()
                    .fg(status_color(state, theme)),
            );
        }
    }
    lines.push(line);
    lines
}

fn portfolio(
    f: &mut Frame,
    area: Rect,
    p: &Profile,
    indices: &[usize],
    selected: usize,
    theme: &Theme,
) {
    let available = area.width;
    let network = (available.saturating_sub(64)).clamp(7, 20);
    let numeric = available - network - 9;
    let balance = (numeric / 4).max(9);
    let price = (numeric - balance) / 2;
    let usd = numeric - balance - price;
    let widths = vec![
        Length(network),
        Length(5),
        Length(balance),
        Length(price),
        Length(usd),
    ];
    let header = vec![
        Cell::from("Network"),
        Cell::from("Asset"),
        Cell::from(Line::from("Balance").right_aligned()),
        Cell::from(Line::from("Price USD").right_aligned()),
        Cell::from(Line::from("USD Balance").right_aligned()),
    ];
    let rows = indices.iter().map(|&i| {
        let a = &p.accounts()[i];
        let n = a.chain();
        let active = i == selected;
        let change = a.change();
        let amount = reading(
            a.balance()
                .map_or_else(|| "-".into(), |(v, _)| crate::compact_balance(&v)),
            balance,
            a.balance_status,
            None,
            active,
            theme,
        );
        let quote = reading(
            a.unit_price().unwrap_or_else(|| "-".into()),
            price,
            a.price_status,
            change
                .as_ref()
                .map(|c| (c.percent.as_str(), c.direction))
                .or_else(|| {
                    a.price_status
                        .success()
                        .filter(|ok| *ok)
                        .map(|_| ("n/a", Ordering::Equal))
                }),
            active,
            theme,
        );
        let value = reading(
            a.usd_balance().unwrap_or_else(|| "-".into()),
            usd,
            LookupStatus::default(),
            change
                .as_ref()
                .and_then(|c| Some((c.usd.as_deref()?, c.direction))),
            active,
            theme,
        );
        let height = amount.height().max(quote.height()).max(value.height());
        let name = if n.name.len() > network as usize {
            n.slug
        } else {
            n.name
        };
        let cells = vec![
            Cell::from(name),
            Cell::from(n.symbol),
            Cell::from(amount),
            Cell::from(quote),
            Cell::from(value),
        ];
        let row = Row::new(cells).height(height as u16);
        if i == selected {
            row.bg(theme.highlight).fg(theme.background).bold()
        } else {
            row
        }
    });
    let table = Table::new(rows, widths).header(Row::new(header).fg(theme.muted).bold());
    let mut state =
        TableState::default().with_selected(indices.iter().position(|&i| i == selected));
    f.render_stateful_widget(table, area, &mut state);
}

impl App {
    pub(super) fn draw(&self, f: &mut Frame, p: &Profile) {
        let area = f.area();
        let theme = &THEMES[if self.screen == Screen::Themes {
            self.cursor
        } else {
            self.theme
        }];
        f.render_widget(Block::new().bg(theme.background).fg(theme.text), area);
        if !fits(area.width, area.height) {
            f.render_widget(
                Paragraph::new(Line::from(vec![
                    "Resize to 50 × 21 or larger · ".into(),
                    "[Esc]".fg(theme.highlight).bold(),
                    " Quit".into(),
                ]))
                .wrap(Wrap { trim: true }),
                area,
            );
            return;
        }
        let width = area.width.min(92);
        let mut pane = Rect::new((area.width - width) / 2 + 2, 1, width - 4, area.height - 2);
        let status_height = if self.screen == Screen::Home && !p.accounts().is_empty() {
            pane = Rect::new(area.x + 2, area.y + 1, area.width - 4, area.height - 1);
            1
        } else {
            3
        };
        let header_height = if pane.height == 20 && status_height == 1 {
            1
        } else {
            2
        };
        let hints = shortcuts(
            self.screen,
            p.accounts().is_empty(),
            pane.width.into(),
            theme,
        );
        let [head, body, status, keys] = Layout::vertical([
            Length(header_height),
            Min(0),
            Length(status_height),
            Length(hints.len().max(2) as u16),
        ])
        .areas(pane);
        f.render_widget(
            Line::from(vec![
                " Mnyala Wallet "
                    .fg(theme.background)
                    .bg(theme.accent)
                    .bold(),
                "   WATCH ONLY".fg(theme.muted),
            ]),
            head,
        );
        match self.screen {
            Screen::Home if p.accounts().is_empty() => {
                let [_, title, tag, action, detail, _] = Layout::vertical([
                    Fill(1),
                    Length(2),
                    Length(2),
                    Length(2),
                    Length(3),
                    Fill(1),
                ])
                .areas(body);
                f.render_widget(Line::from("Welcome to Mnyala").centered().bold(), title);
                f.render_widget(
                    Line::from("Your keys. Your devices.")
                        .centered()
                        .fg(theme.muted),
                    tag,
                );
                f.render_widget(
                    Line::from(
                        "  ›  Create wallet  "
                            .bg(theme.highlight)
                            .fg(theme.background)
                            .bold(),
                    )
                    .centered(),
                    action,
                );
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from("Default group · Main"),
                        Line::from(vec![
                            "[i]".fg(theme.highlight).bold(),
                            " Import watch-only address".into(),
                        ]),
                    ])
                    .centered()
                    .fg(theme.muted),
                    detail,
                );
            }
            Screen::Home => {
                let (members, pos, network) = self.selection(p);
                let (group, wallet) = self.location(p);
                let (total, missing, change) = p.wallet_summary((group, wallet));
                let inner_width = usize::from(body.width - 3);
                let mut summary = vec![Line::from(vec![
                    group.fg(theme.muted),
                    "  /  ".fg(theme.accent),
                    wallet.fg(theme.text).bold(),
                    "  ·  24h change".fg(theme.muted),
                ])];
                let mut value = Line::from(
                    format!(
                        "Total Portfolio  {}",
                        total.as_deref().unwrap_or("Unavailable")
                    )
                    .fg(theme.highlight)
                    .bold(),
                );
                if let Some(change) = &change {
                    let delta = format!(
                        "({} {})",
                        change.usd.as_deref().unwrap_or("—"),
                        change.percent
                    )
                    .fg(change_color(change.direction, false, theme))
                    .bold();
                    if value.width() + 1 + delta.width() > inner_width {
                        summary.push(value);
                        value = Line::default();
                    } else {
                        value.push_span(" ");
                    }
                    value.push_span(delta);
                }
                if total.is_some() && change.is_none() && missing == 0 {
                    value.push_span(" (24h n/a)".fg(theme.muted));
                }
                summary.push(value);
                if total.is_some() && missing > 0 {
                    summary.push(Line::from(format!("Partial, {missing} missing")).fg(theme.muted));
                }
                let content_height = summary
                    .iter()
                    .map(|line| line.width().div_ceil(inner_width) as u16)
                    .sum::<u16>();
                let a = &p.accounts()[self.account];
                let n = a.chain();
                let balance_age = a
                    .balance()
                    .map_or_else(|| "—".into(), |(_, t)| crate::age(t));
                let price_age = a.price().map_or_else(|| "—".into(), |(_, t)| crate::age(t));
                let heading = if members[pos].len() > 1 {
                    format!(
                        " [←→] {}/{}   {} · {} ",
                        network + 1,
                        members[pos].len(),
                        n.name,
                        n.account_type()
                    )
                } else {
                    format!(" {} · {} ", n.name, n.account_type())
                };
                let block = Block::bordered()
                    .bg(theme.panel)
                    .border_style(theme.accent)
                    .title(Line::from(heading).fg(theme.highlight).bold())
                    .title_bottom(
                        Line::from(format!(" Balance {balance_age} · Price {price_age} "))
                            .fg(theme.text),
                    )
                    .padding(Padding::horizontal(1));
                let width = usize::from(block.inner(body).width);
                let mut details = vec![Line::from(n.scope()).fg(theme.muted)];
                for (i, part) in a.address().as_bytes().chunks(width - 9).enumerate() {
                    let label = if i == 0 { "Address  " } else { "         " };
                    details.push(Line::from(vec![
                        label.fg(theme.highlight),
                        std::str::from_utf8(part)
                            .expect("ASCII watch address")
                            .bold(),
                    ]));
                }
                details.extend(provider_lines(
                    "Balance",
                    n.balance_providers(),
                    a.balance_status,
                    width,
                    theme,
                ));
                let (primary, backup) = n.price_providers();
                details.extend(provider_lines(
                    "Price",
                    (primary, Some(backup)),
                    a.price_status,
                    width,
                    theme,
                ));
                let info_height = details.len() as u16 + 2;
                let pad = u16::from(body.height >= content_height + info_height + 9);
                let panel = Block::default()
                    .bg(theme.panel)
                    .borders(Borders::LEFT)
                    .border_style(theme.accent)
                    .padding(Padding::new(1, 1, pad, pad));
                let [title, rows, info] = Layout::vertical([
                    Length(content_height + 2 * pad),
                    Min(2),
                    Length(info_height),
                ])
                .areas(body);
                f.render_widget(
                    Line::from(format!("Account {}/{}", pos + 1, members.len()).fg(theme.muted))
                        .right_aligned(),
                    head,
                );
                f.render_widget(
                    Paragraph::new(summary)
                        .block(panel)
                        .wrap(Wrap { trim: false }),
                    title,
                );
                let indices: Vec<_> = members.iter().flatten().copied().collect();
                portfolio(f, rows, p, &indices, self.account, theme);
                f.render_widget(Paragraph::new(details).block(block), info);
            }
            Screen::Themes => {
                let [title, choices, sample] =
                    Layout::vertical([Length(2), Length(THEMES.len() as u16 + 1), Min(3)])
                        .areas(body);
                f.render_widget(Line::from("Choose theme").bold(), title);
                let items = THEMES
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        format!(
                            "{:<10} {}{}",
                            t.name,
                            t.description,
                            if i == self.theme { " ✓" } else { "" }
                        )
                    })
                    .collect();
                list(f, choices, items, self.cursor, theme);
                let preview = Paragraph::new(vec![
                    Line::from("Portfolio preview").fg(theme.muted),
                    Line::from("Total Portfolio  $1,234.56 USD")
                        .fg(theme.highlight)
                        .bold(),
                    Line::from("Main  /  Watch Only").fg(theme.text),
                ])
                .block(
                    Block::default()
                        .bg(theme.panel)
                        .borders(Borders::LEFT)
                        .border_style(theme.accent)
                        .padding(Padding::new(2, 1, 1, 0)),
                );
                f.render_widget(preview, sample);
            }
            Screen::Wallets | Screen::Groups => {
                let groups = self.screen == Screen::Groups;
                let [title, rows] = Layout::vertical([Length(2), Min(1)]).areas(body);
                f.render_widget(
                    Line::from(if groups {
                        "Switch group"
                    } else {
                        "Group  /  Wallet"
                    })
                    .bold(),
                    title,
                );
                list(
                    f,
                    rows,
                    destinations(p, groups)
                        .into_iter()
                        .map(|((g, w), _)| {
                            if groups {
                                g.to_owned()
                            } else {
                                format!("{g}  /  {w}")
                            }
                        })
                        .collect(),
                    self.cursor,
                    theme,
                );
            }
            Screen::RenameGroup => {
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from("Rename group").bold(),
                        Line::from(format!("Current group · {}", self.location(p).0))
                            .fg(theme.muted),
                        Line::raw(""),
                        Line::raw("New group name"),
                        Line::from(format!("{}▏", self.group)).fg(theme.highlight),
                        Line::from(format!(
                            "Up to {NAME_LIMIT} characters · A–Z, a–z, 0–9, ._-"
                        ))
                        .fg(theme.muted),
                        Line::raw(""),
                        Line::raw("Applies to every wallet in this group."),
                    ])
                    .wrap(Wrap { trim: false }),
                    body,
                );
            }
            Screen::Group | Screen::Wallet => {
                let group = self.screen == Screen::Group;
                let (label, text, default) = if group {
                    ("Group name", &self.group, self.location(p).0)
                } else {
                    ("Wallet name", &self.wallet, WATCH_ONLY)
                };
                let context = if group {
                    "Use an existing group or name a new one.".to_string()
                } else {
                    format!("Group · {}", self.group)
                };
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from("Create wallet").bold(),
                        Line::from(context).fg(theme.muted),
                        Line::raw(""),
                        Line::raw(label),
                        Line::from(format!("{text}▏")).fg(theme.highlight),
                        Line::raw(format!("Leave blank for {default}")),
                        Line::raw(""),
                        Line::from(format!(
                            "Up to {NAME_LIMIT} characters · A–Z, a–z, 0–9, ._-"
                        ))
                        .fg(theme.muted),
                        Line::from("Use a local label. Never enter secrets.").fg(theme.muted),
                    ])
                    .wrap(Wrap { trim: false }),
                    body,
                );
            }
            Screen::Source => {
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from(format!("{}  /  {}", self.group, self.wallet)).bold(),
                        Line::raw(""),
                        Line::raw("Wallet source"),
                        Line::from(
                            " › Watch Only "
                                .bg(theme.highlight)
                                .fg(theme.background)
                                .bold(),
                        ),
                        Line::from("   Seed Phrase     Unavailable").fg(theme.muted),
                        Line::from("   Private Key     Unavailable").fg(theme.muted),
                        Line::raw(""),
                        Line::raw("Only public addresses are supported."),
                        Line::raw("Save the first account to create the wallet."),
                    ])
                    .wrap(Wrap { trim: false }),
                    body,
                );
            }
            Screen::Networks => {
                let results = self.results();
                let [title, search, rows, scope] =
                    Layout::vertical([Length(2), Length(2), Min(1), Length(2)]).areas(body);
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from(format!("{}  /  {}", self.group, self.wallet)).fg(theme.muted),
                        Line::from(format!("Choose network   ·   {} results", results.len()))
                            .bold(),
                    ]),
                    title,
                );
                let start = self.filter.len().saturating_sub(search.width as usize - 11);
                f.render_widget(
                    Line::from(format!("Filter   {}▏", &self.filter[start..])).fg(theme.highlight),
                    search,
                );
                let items = results
                    .iter()
                    .map(|n| format!("{:<20} {}", n.name, n.symbol))
                    .collect();
                list(f, rows, items, self.network, theme);
                let text = results
                    .get(self.network)
                    .map_or("No match. Backspace to edit.", |n| n.scope());
                f.render_widget(
                    Paragraph::new(text)
                        .wrap(Wrap { trim: true })
                        .fg(theme.muted),
                    scope,
                );
            }
            Screen::Address => {
                let n = self.selected();
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from(format!("{} · {}", n.name, n.symbol)).bold(),
                        Line::from(n.account_type()).fg(theme.highlight),
                        Line::from(n.scope()).fg(theme.muted),
                        Line::raw(""),
                        Line::raw("Public address"),
                        Line::from(format!("{}▏", self.address)).fg(theme.highlight),
                        Line::raw(""),
                        Line::from("Never paste private keys or recovery words.").fg(theme.muted),
                    ])
                    .wrap(Wrap { trim: false }),
                    body,
                );
            }
            Screen::Delete => {
                let [heading, details] = Layout::vertical([Length(1), Min(1)]).areas(body);
                f.render_widget(
                    Line::from("Delete watch-only account?")
                        .fg(theme.danger)
                        .bold(),
                    heading,
                );
                let summary = crate::deletion_summary(p, self.account).expect("selected account");
                f.render_widget(Paragraph::new(summary).wrap(Wrap { trim: true }), details);
            }
            Screen::Review => {
                let n = self.selected();
                let (group, wallet) = (&self.group, &self.wallet);
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from(format!("{group}  /  {wallet}")).fg(theme.muted),
                        Line::from(format!("Confirm import · {}", n.name)).bold(),
                        Line::from(self.address.as_str()).fg(theme.highlight),
                        Line::from("Public address sent to").fg(theme.muted),
                        Line::raw(n.balance_hosts()),
                        Line::from(format!("{} price + 24h comparison", n.symbol)).fg(theme.muted),
                        Line::raw(n.price_host()),
                        Line::from("Refreshes on wallet open and switch.").fg(theme.highlight),
                    ])
                    .wrap(Wrap { trim: false }),
                    body,
                );
            }
        };
        f.render_widget(
            Paragraph::new(self.message.as_str())
                .fg(theme.highlight)
                .wrap(Wrap { trim: true }),
            status,
        );
        f.render_widget(Paragraph::new(hints), keys);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_colors_and_reading_marks_follow_the_latest_attempt() {
        for theme in THEMES {
            for (primary, backup, first, second, mark) in [
                (None, None, theme.muted, theme.muted, ""),
                (Some(true), None, theme.success, theme.muted, "✓"),
                (Some(false), None, theme.failure, theme.muted, "✗"),
                (Some(false), Some(true), theme.failure, theme.success, "✓"),
                (Some(false), Some(false), theme.failure, theme.failure, "✗"),
            ] {
                let status = LookupStatus { primary, backup };
                let lines = provider_lines(
                    "Price",
                    ("coins.llama.fi", Some("api.kraken.com")),
                    status,
                    72,
                    theme,
                );
                assert_eq!(lines.len(), 1);
                assert_eq!(
                    lines[0].to_string(),
                    "Price    [coins.llama.fi] [api.kraken.com]"
                );
                assert_eq!(lines[0].spans[1].style.fg, Some(first));
                assert_eq!(lines[0].spans[3].style.fg, Some(second));
                let cell = reading("$12.50".into(), 9, status, None, false, theme);
                assert_eq!(
                    cell.lines[0].to_string().trim(),
                    format!("$12.50 {mark}").trim()
                );
            }
        }
    }

    #[test]
    fn selected_change_and_trailing_mark_inherit_the_row_background() {
        use ratatui::{buffer::Buffer, widgets::Widget};
        let status = LookupStatus {
            primary: Some(true),
            backup: None,
        };
        for theme in THEMES {
            for width in [10, 28] {
                let text = reading(
                    "$48,380".into(),
                    width,
                    status,
                    Some(("-2.72%", Ordering::Less)),
                    true,
                    theme,
                );
                let area = Rect::new(0, 0, width, text.height() as u16);
                let mut buffer = Buffer::empty(area);
                let row = Row::new([Cell::from(text)])
                    .height(area.height)
                    .bg(theme.highlight);
                Table::new([row], [Length(width)]).render(area, &mut buffer);
                let contents: String = buffer.content.iter().map(|c| c.symbol()).collect();
                assert!(contents.trim_end().ends_with("(-2.72%) ✓"));
                let mark = buffer.content.last().unwrap();
                assert_eq!(mark.symbol(), "✓");
                assert_eq!(mark.bg, theme.highlight);
                assert_eq!(mark.fg, theme.selected_success);
                let pct = buffer
                    .content
                    .iter()
                    .find(|cell| cell.symbol() == "%")
                    .unwrap();
                assert_eq!(pct.fg, theme.selected_failure);
                assert_eq!(pct.bg, theme.highlight);
            }
        }
    }
}

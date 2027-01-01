mod confirmation;
mod monitor;
use super::recovery::{Recovery, WORD_SLOTS, WordGrid};
use super::theme::{PAIRS, THEMES, Theme};
use super::{App, Entry, NAME_LIMIT, Profile, Screen, Step};
use mnyawa_wallet::watch::vault::monero::ScanStatus;
use mnyawa_wallet::watch::{
    LookupStatus,
    vault::{NetworkProgress, ScanState},
};
use ratatui::{
    Frame,
    layout::{Constraint::*, Layout, Rect},
    style::{Color, Stylize},
    text::{Line, Text},
    widgets::{Block, Borders, Cell, List, ListState, Padding, Paragraph, Row, Table, Wrap},
};
use std::cmp::Ordering;

pub fn fits(w: u16, h: u16) -> bool {
    w >= 50 && h >= 21
}

fn shortcuts(
    screen: Screen,
    entry: Option<Entry>,
    empty: bool,
    width: usize,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let actions: &[(&str, &str)] = match screen {
        Screen::Search => &[("↑↓", "Select"), ("Enter", "Go to asset"), ("Esc", "Back")],
        Screen::Home if empty => &[
            ("Enter", "Open"),
            ("w", "Wallets"),
            ("i", "Import"),
            ("t", "Themes"),
            ("q", "Quit"),
        ],
        Screen::Home => &[
            ("w", "Wallets"),
            ("↑↓", "Row"),
            ("i", "Add"),
            ("Enter", "Details"),
            ("d", "Delete Account"),
            ("p", "Proof"),
            ("r", "Refresh Wallet"),
            ("t", "Theme"),
            ("q", "Quit"),
        ],
        Screen::Themes => &[
            ("↑↓", "Move"),
            ("←→", "Mode"),
            ("Enter", "Save"),
            ("Esc", "Back"),
        ],
        Screen::Wallets if matches!(entry, Some(Entry::NewGroup | Entry::NewWallet(_))) => {
            &[("↑↓", "Select"), ("Enter", "Create"), ("Esc", "Close")]
        }
        Screen::Wallets => &[
            ("↑↓", "Select"),
            if matches!(entry, Some(Entry::Group(..))) {
                ("←→", "Fold")
            } else {
                ("←", "Group")
            },
            ("Shift+↑↓", "Move"),
            (
                "Enter",
                if matches!(entry, Some(Entry::Group(..))) {
                    "Toggle"
                } else {
                    "Open"
                },
            ),
            ("a", "Add"),
            ("e", "Rename"),
            ("d", "Delete"),
            ("Esc", "Close"),
        ],
        Screen::DeleteGroup => &[
            ("y", "Delete group"),
            ("Enter", "Cancel"),
            ("Esc", "Cancel"),
        ],
        Screen::DeleteWallet => &[
            ("y", "Delete wallet"),
            ("Enter", "Cancel"),
            ("Esc", "Cancel"),
        ],
        Screen::RenameWallet | Screen::AddGroup | Screen::RenameGroup => {
            &[("Enter", "Save"), ("Ctrl+U", "Clear"), ("Esc", "Cancel")]
        }
        Screen::Wallet => &[("Enter", "Continue"), ("Ctrl+U", "Clear"), ("Esc", "Back")],
        Screen::Source => &[("↑↓", "Source"), ("Enter", "Choose"), ("Esc", "Back")],
        Screen::Recovery => &[("Esc", "Cancel")],
        Screen::Networks => &[("↑↓", "Select"), ("Enter", "Choose"), ("Esc", "Back")],
        Screen::Address => &[("Enter", "Review"), ("Ctrl+U", "Clear"), ("Esc", "Back")],
        Screen::Stake => &[("Enter", "Review"), ("Ctrl+U", "Clear"), ("Esc", "Cancel")],
        Screen::ReviewStake => &[("y", "Confirm"), ("Esc", "Cancel")],
        Screen::Token => &[("Esc", "Cancel")],
        Screen::RemoveToken => &[("y", "Remove token"), ("Esc", "Cancel")],
        Screen::Delete => &[
            ("y", "Delete Account"),
            ("Esc", "Cancel"),
            ("Enter", "Cancel"),
        ],
        Screen::Names => &[("Esc", "Back")],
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

fn list(
    f: &mut Frame,
    area: Rect,
    items: Vec<impl Into<ratatui::widgets::ListItem<'static>>>,
    index: usize,
    theme: &Theme,
) {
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

pub(super) fn change_color(direction: Ordering, selected: bool, theme: &Theme) -> Color {
    match direction {
        Ordering::Equal => {
            if selected {
                theme.background
            } else {
                theme.muted
            }
        }
        Ordering::Greater => theme.holding_colors(selected).gain,
        Ordering::Less => theme.holding_colors(selected).loss,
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
    status: Option<bool>,
    change: Option<(&str, Ordering)>,
    selected: bool,
    theme: &Theme,
) -> Text<'static> {
    let mark_width = if status.is_some() { 2 } else { 0 };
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
    if let Some(ok) = status {
        let mark = if ok { " ✓" } else { " ✗" };
        text.lines
            .last_mut()
            .unwrap()
            .push_span(mark.fg(status_color_on_row(ok, selected, theme)).bold());
    }
    text
}

pub(super) fn asset_providers(
    a: &crate::Account,
    selected: Option<usize>,
    width: usize,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let n = a.chain();
    let token = selected.map(|i| &a.tokens()[i]);
    let mut details = provider_lines(
        "Balance",
        if n.slug == "xmr" {
            ("xmr-node.cakewallet.com:18081", None)
        } else if token.is_some() {
            n.token_providers()
        } else {
            n.balance_providers()
        },
        token.map_or(a.balance_status, |t| t.balance_status),
        a.monero_status() == ScanStatus::Active,
        width,
        theme,
    );
    let (primary, backup) = n.price_providers();
    details.extend(provider_lines(
        "Price",
        if token.is_some() && n.slug == "hypercore" {
            (n.host, None)
        } else if token.is_some() {
            ("coins.llama.fi", None)
        } else {
            (primary, Some(backup))
        },
        token.map_or(a.price_status, |t| t.price_status),
        false,
        width,
        theme,
    ));
    details
}

fn provider_lines(
    label: &str,
    hosts: (&str, Option<&str>),
    status: LookupStatus,
    active: bool,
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
                    .fg(if active {
                        theme.pending
                    } else {
                        status_color(state, theme)
                    }),
            );
        }
    }
    lines.push(line);
    lines
}

// Keep full public addresses in the selected account's details panel.
fn near_label(address: &str, width: usize) -> String {
    let implicit = mnyawa_chains::near::implicit(address);
    let label = if implicit {
        address
    } else {
        address.strip_suffix(".near").unwrap_or(address)
    };
    let prefix = if implicit && width >= 10 { "Key " } else { "" };
    let side = ((width - prefix.len() - 1) / 2)
        .min(4)
        .min(label.len().saturating_sub(1) / 2);
    if side == 0 {
        return format!("{}…", &label[..1]);
    }
    format!(
        "{prefix}{}…{}",
        &label[..side],
        &label[label.len() - side..]
    )
}

fn monero_status(blocks: Option<(u64, u64)>) -> String {
    match blocks {
        None => "[#…/#…]".into(),
        Some((current, latest)) => format!("[#{current}/#{latest}]"),
    }
}

fn monero_heading(blocks: Option<(u64, u64)>) -> String {
    format!(" Monero · Privacy  {} ", monero_status(blocks))
}

fn portfolio_scope(n: &mnyawa_chains::Network) -> &'static str {
    match n.slug {
        "hypercore" => "Spot · Earn · Staked",
        "tao" => "Free TAO + estimated stake",
        "near" => "Liquid + pool stake",
        "icp" => "Ledger account",
        _ => n.scope(),
    }
}

fn portfolio_columns(available: u16, min_network: u16) -> [u16; 5] {
    let network = available.saturating_sub(56).clamp(min_network, 20);
    let numeric = available - network - 9;
    let balance = (numeric / 4).max(9);
    let price = (numeric - balance) / 2;
    let usd = numeric - balance - price;
    [network, 5, balance, price, usd]
}

fn portfolio_table(rows: Vec<Row<'static>>, widths: [u16; 5], theme: &Theme) -> Table<'static> {
    let [_, _, _, price, usd] = widths;
    let header = vec![
        Cell::from("Network"),
        Cell::from("Asset"),
        Cell::from(Line::from("Balance").right_aligned()),
        Cell::from(Line::from(if price < 9 { "Price $" } else { "Price USD" }).right_aligned()),
        Cell::from(Line::from(if usd < 11 { "Value USD" } else { "USD Balance" }).right_aligned()),
    ];
    Table::new(rows, widths.map(Length)).header(Row::new(header).fg(theme.muted).bold())
}

fn group_heading(near: bool, count: usize, active: bool, theme: &Theme) -> Line<'static> {
    let (title, unit) = if near {
        ("[Near Accounts]", "addresses")
    } else {
        ("[EVM Accounts]", "networks")
    };
    let color = if active { theme.highlight } else { theme.text };
    Line::from(vec![
        title.fg(color).bold(),
        format!("  {count} {unit}").fg(theme.muted),
    ])
    .bg(theme.group_header)
}

fn portfolio_panel(theme: &Theme, pad: u16) -> Block<'static> {
    Block::default()
        .bg(theme.panel)
        .borders(Borders::LEFT)
        .border_style(theme.accent)
        .padding(Padding::new(1, 1, pad, pad))
}

fn theme_preview(f: &mut Frame, area: Rect, theme: &Theme) {
    let details_height = if area.height >= 14 { 3 } else { 0 };
    let show_wallet = area.height >= 12 + details_height;
    let pad = u16::from(area.height >= 17);
    let [_, summary, area, details] = Layout::vertical([
        Fill(1),
        Length(2 + u16::from(show_wallet) + 2 * pad),
        Length(9),
        Length(details_height),
    ])
    .areas(area);
    let mut lines = Vec::new();
    if show_wallet {
        lines.push(Line::from(vec![
            "Main".fg(theme.muted),
            "  /  ".fg(theme.accent),
            "Watch Only".fg(theme.text).bold(),
            "  ·  24h change".fg(theme.muted),
        ]));
    }
    lines.push(Line::from(vec![
        "Total Portfolio  $175.00 USD  ".fg(theme.highlight).bold(),
        "(+$5.00)".fg(theme.holdings.gain),
    ]));
    let panel = portfolio_panel(theme, pad)
        .borders(Borders::TOP | Borders::LEFT)
        .title(
            Line::from(" Portfolio preview ")
                .fg(theme.text)
                .bold()
                .centered(),
        );
    f.render_widget(Paragraph::new(lines).block(panel), summary);
    if details_height > 0 {
        let block = Block::bordered()
            .bg(theme.panel)
            .border_style(theme.accent)
            .title(
                Line::from(" [←→] 1/2   Ethereum · EVM ")
                    .fg(theme.highlight)
                    .bold(),
            )
            .title_bottom(" Balance now · Price now ")
            .padding(Padding::horizontal(1));
        f.render_widget(
            Paragraph::new(Line::from(vec![
                "Address  ".fg(theme.highlight),
                "0x1234…abcd".bold(),
            ]))
            .block(block),
            details,
        );
    }
    let widths = portfolio_columns(area.width, 11);
    let colors = &theme.holdings;
    let row = |[name, symbol, balance, price, value, delta]: [&'static str; 6], color, active| {
        let direction = if delta.starts_with('+') {
            Ordering::Greater
        } else {
            Ordering::Less
        };
        let dollars = reading(
            value.into(),
            widths[4],
            None,
            (!delta.is_empty()).then_some((delta, direction)),
            active,
            theme,
        );
        let ticker = if name.starts_with("  ") {
            Cell::from(symbol).bold()
        } else {
            Cell::from(symbol)
        };
        Row::new(vec![
            Cell::from(name),
            ticker,
            Cell::from(Line::from(balance).right_aligned()),
            Cell::from(Line::from(price).right_aligned()),
            Cell::from(dollars),
        ])
        .fg(color)
    };
    let mut rows = vec![
        row(
            ["Hyperliquid", "HYPE", "2", "$40", "$80", "+$4"],
            theme.text,
            false,
        ),
        row(
            ["  ├─ Staked", "", "1", "", "$40", "+$2"],
            colors.staked,
            false,
        ),
        row(
            ["  ├─ Spot", "USDC", "25", "$1", "$25", ""],
            colors.spot,
            false,
        ),
        row(
            ["  └─ Earn", "XYZ", "5", "$3", "$15", "-$1"],
            colors.earn,
            false,
        ),
    ];
    let heading = Rect::new(area.x, area.y + 1 + rows.len() as u16, area.width, 1);
    rows.extend([
        Row::new([""]),
        row(
            ["• Ethereum", "ETH", "0.004", "$2,000", "$8", "+$1"],
            theme.background,
            true,
        )
        .bg(theme.highlight)
        .bold(),
        row(
            ["• Base", "ETH", "0.002", "$2,000", "$4", ""],
            theme.text,
            false,
        )
        .bg(theme.group_row),
        row(
            ["  └─ Token", "ABC", "3", "$1", "$3", "-$1"],
            colors.token,
            false,
        )
        .bg(theme.group_row),
    ]);
    f.render_widget(portfolio_table(rows, widths, theme), area);
    f.render_widget(group_heading(false, 2, true, theme), heading);
}

fn portfolio(
    f: &mut Frame,
    area: Rect,
    p: &Profile,
    groups: &[Vec<usize>],
    app: &App,
    scanning: Option<usize>,
    theme: &Theme,
) {
    let selected = (app.account, app.token);
    let available = area.width;
    let min_network = if groups.iter().flatten().any(|&i| {
        let a = &p.accounts()[i];
        a.chain().is_evm()
            || !a.tokens().is_empty()
            || a.show_stake()
            || a.chain().slug == "hypercore"
    }) {
        11
    } else {
        7
    };
    let branch = |last: bool| if last { "  └─" } else { "  ├─" };
    let widths = portfolio_columns(available, min_network);
    let [network, _, balance, price, usd] = widths;
    let indices = groups
        .iter()
        .enumerate()
        .flat_map(|(group, indices)| indices.iter().map(move |&i| (group, i)));
    let rows: Vec<_> = indices
        .flat_map(|(group, i)| {
            std::iter::once(None)
                .chain((0..p.accounts()[i].visible_tokens().len()).map(Some))
                .map(move |pos| (group, i, pos))
        })
        .map(|(group, i, pos)| {
            let a = &p.accounts()[i];
            let n = a.chain();
            let active = (i, pos) == selected;
            let colors = theme.holding_colors(active);
            let token = pos.map(|j| &a.tokens()[j]);
            let (
                symbol,
                balance_value,
                unit_price,
                usd_value,
                change,
                balance_status,
                price_status,
                cached_balance,
                cached_price,
            ) = if let Some(t) = token {
                (
                    t.symbol(),
                    t.balance(),
                    t.price().map(|v| v.0),
                    if t.included() {
                        Some("Included".into())
                    } else {
                        t.usd_balance()
                    },
                    t.change(),
                    t.balance_status,
                    t.price_status,
                    t.cached_balance(),
                    t.cached_price(),
                )
            } else {
                (
                    n.symbol,
                    a.balance(),
                    a.unit_price(),
                    a.usd_balance(),
                    a.change(),
                    a.balance_status,
                    a.price_status,
                    a.cached_balance(),
                    a.cached_price(),
                )
            };
            let label = |v: String, cached| if cached { format!("~{v}") } else { v };
            let mut amount = if scanning == Some(i) {
                Text::from(Line::from("Scanning").right_aligned())
            } else {
                reading(
                    label(
                        balance_value
                            .map_or_else(|| "-".into(), |(v, _)| crate::compact_balance(&v)),
                        cached_balance,
                    ),
                    balance,
                    balance_status.success(),
                    None,
                    active,
                    theme,
                )
            };
            let quote = reading(
                label(unit_price.unwrap_or_else(|| "-".into()), cached_price),
                price,
                price_status.success(),
                change
                    .as_ref()
                    .map(|c| (c.percent.as_str(), c.direction))
                    .or_else(|| {
                        price_status
                            .success()
                            .filter(|ok| *ok)
                            .map(|_| ("n/a", Ordering::Equal))
                    }),
                active,
                theme,
            );
            let mut value = reading(
                usd_value.map_or_else(|| "-".into(), |v| label(v, cached_balance || cached_price)),
                usd,
                None,
                change
                    .as_ref()
                    .and_then(|c| Some((c.usd.as_deref()?, c.direction))),
                active,
                theme,
            );
            let height = amount
                .height()
                .max(quote.height())
                .max(value.height())
                .max(1);
            let grouped = groups[group].len() > 1;
            let indent = if grouped { "• " } else { "" };
            let name = if grouped && !app.hidden && n.slug == "near" {
                near_label(a.address(), usize::from(network) - 2)
            } else if n.name.len() + indent.chars().count() <= usize::from(network) {
                n.name.to_owned()
            } else if n.is_evm() {
                n.slug.to_ascii_uppercase()
            } else {
                n.slug.to_owned()
            };
            let (name, foreground) = if let Some(j) = pos {
                let prefix = branch(j + 1 == a.tokens().len());
                let kind = a.tokens()[j].hyper_kind().unwrap_or("Token");
                let color = match kind {
                    "Spot" => colors.spot,
                    "Earn" => colors.earn,
                    _ => colors.token,
                };
                (format!("{prefix} {kind}"), color)
            } else {
                let color = if active { theme.background } else { theme.text };
                (format!("{indent}{name}"), color)
            };
            let mut name = Text::from(name);
            // Stake belongs to the network row. Keep token indices and scrolling stable.
            if pos.is_none() && a.show_stake() {
                let title = Line::from(format!("{} Staked", branch(a.visible_tokens().is_empty())))
                    .fg(colors.staked);
                name.lines.resize(height, Line::default());
                name.lines.push(title);
                let quantity = match a.staked() {
                    Some((v, _)) => label(crate::compact_balance(&v), a.stake_cached()),
                    None if a.stake_failed() => "?".into(),
                    None if a.stake_zero() => "0".into(),
                    None => "-".into(),
                };
                amount.lines.resize(height, Line::default());
                amount.lines.extend(
                    reading(quantity, balance, a.stake_status(), None, active, theme)
                        .lines
                        .into_iter()
                        .map(|line| line.fg(colors.staked)),
                );
                let dollars = if a.stake_failed() {
                    "Failed".to_owned()
                } else if n.stake_in_balance() {
                    "Included".to_owned()
                } else {
                    a.stake_usd().map_or_else(
                        || "-".into(),
                        |v| label(v, a.stake_cached() || a.cached_price()),
                    )
                };
                value.lines.resize(height, Line::default());
                let stake_change = a.stake_change();
                let stake_value = reading(
                    dollars,
                    usd,
                    None,
                    stake_change
                        .as_ref()
                        .and_then(|c| Some((c.usd.as_deref()?, c.direction))),
                    active,
                    theme,
                );
                value
                    .lines
                    .extend(stake_value.lines.into_iter().map(|mut line| {
                        line.style.fg.get_or_insert(colors.staked);
                        line
                    }));
            }
            if pos.is_none() && a.tokens_collapsed() && !a.tokens().is_empty() {
                name.lines.push(
                    Line::from(format!(
                        "▸ {} {}",
                        a.tokens().len(),
                        if a.tokens().len() == 1 {
                            "token"
                        } else {
                            "tokens"
                        }
                    ))
                    .fg(colors.token),
                );
            }
            if app.hidden {
                for column in [&mut amount, &mut value] {
                    *column = Text::from(Line::from("••••").right_aligned());
                    if pos.is_none() && a.show_stake() {
                        column.lines.resize(height, Line::default());
                        column.lines.push(Line::from("••••").right_aligned());
                    }
                }
            }
            let height = height
                .max(amount.height())
                .max(value.height())
                .max(name.height());
            let ticker = Cell::from(if symbol.len() > 5 {
                format!("{}…", &symbol[..4])
            } else {
                symbol.to_owned()
            });
            let cells = vec![
                Cell::from(name),
                if token.is_some() {
                    ticker.bold()
                } else {
                    ticker
                },
                Cell::from(amount),
                Cell::from(quote),
                Cell::from(value),
            ];
            let row = Row::new(cells).height(height as u16).fg(foreground);
            let row = if active {
                row.bg(theme.highlight).bold()
            } else if grouped {
                row.bg(theme.group_row)
            } else {
                row
            };
            (group, (i, pos), row, height as u16)
        })
        .collect();

    // Reserve a heading even if the top of the selected group has scrolled off.
    let selected_pos = rows.iter().position(|&(_, i, _, _)| i == selected).unwrap();
    let mut start = selected_pos;
    let mut remaining = area.height.saturating_sub(1);
    let mut next_group = None;
    for pos in (0..=selected_pos).rev() {
        let (group, _, _, height) = rows[pos];
        let heading = next_group != Some(group) && groups[group].len() > 1;
        let Some(left) = remaining.checked_sub(height + u16::from(heading)) else {
            break;
        };
        remaining = left;
        next_group = Some(group);
        start = pos;
    }

    let mut visible = Vec::new();
    let mut headings = Vec::new();
    let mut y = area.y + 1;
    let mut previous = None;
    for (group, i, row, height) in rows.into_iter().skip(start) {
        let heading = previous != Some(group) && groups[group].len() > 1;
        if heading && y + 1 < area.bottom() {
            if i != selected && y + 1 + height > area.bottom() {
                break;
            }
            headings.push((y, group));
            visible.push(Row::new([""]));
            y += 1;
        } else if heading && i != selected {
            break;
        }
        if y >= area.bottom() {
            break;
        }
        visible.push(row.height(height.min(area.bottom() - y)));
        y += height;
        previous = Some(group);
    }
    f.render_widget(portfolio_table(visible, widths, theme), area);
    for (y, group) in headings {
        let members = &groups[group];
        let near = p.accounts()[members[0]].chain().slug == "near";
        f.render_widget(
            group_heading(near, members.len(), members.contains(&selected.0), theme),
            Rect::new(area.x, y, area.width, 1),
        );
    }
}

fn word_grid(f: &mut Frame, area: Rect, theme: &Theme, grid: WordGrid) {
    let cols = if area.width >= 64 { 4 } else { 3 };
    let rows = WORD_SLOTS / cols;
    let stride = if area.height as usize >= rows * 2 + 4 {
        2
    } else {
        1
    };
    let title = vec![
        Line::from(format!("BIP39 · English · {} words", grid.filled)).bold(),
        Line::from("12, 15, 18, 21 or 24 · No BIP39 passphrase").fg(theme.muted),
        Line::from("Test phrases only. Avoid clipboard history.").fg(theme.accent),
        Line::from(if grid.invalid.contains(&true) {
            "! Invalid English BIP39 word"
        } else {
            ""
        })
        .fg(theme.danger),
    ];
    f.render_widget(Paragraph::new(title), area);
    let width = area.width / cols as u16;
    for index in 0..WORD_SLOTS {
        let active = index == grid.active;
        let filled = index < grid.filled;
        let mask = if active {
            format!(
                "{}▏",
                "•".repeat(if filled { grid.typed.min(8) } else { 0 })
            )
        } else if filled {
            "••••".into()
        } else {
            "".into()
        };
        let cell = Rect::new(
            area.x + (index % cols) as u16 * width,
            area.y + 4 + ((index / cols) * stride) as u16,
            width - 1,
            1,
        );
        let marker = if grid.invalid[index] { '!' } else { ' ' };
        let label = format!("{marker}{:>2} {mask}", index + 1);
        let field = Paragraph::new(label);
        let field = if grid.invalid[index] {
            field.bg(theme.danger).fg(theme.background).bold()
        } else if active {
            field.bg(theme.highlight).fg(theme.background).bold()
        } else {
            field
                .bg(theme.panel)
                .fg(if filled { theme.text } else { theme.muted })
        };
        f.render_widget(field, cell);
    }
}

fn scan_grid(f: &mut Frame, area: Rect, theme: &Theme, rows: &[NetworkProgress], tick: usize) {
    use ScanState::*;
    let complete = rows.iter().filter(|r| r.done == r.total).count();
    let done: usize = rows.iter().map(|r| r.done).sum();
    let total: usize = rows.iter().map(|r| r.total).sum();
    let percent = 100 * complete / rows.len();
    let title = if complete == rows.len() {
        "Scan complete"
    } else {
        "Scanning"
    };
    let [heading, bar, counts, grid] =
        Layout::vertical([Length(1), Length(1), Length(2), Min(8)]).areas(area);
    f.render_widget(
        Line::from(format!("{title} · {complete}/{} networks", rows.len())).bold(),
        heading,
    );
    f.render_widget(
        Line::from(format!("{percent}%"))
            .right_aligned()
            .fg(theme.highlight)
            .bold(),
        heading,
    );
    let filled = usize::from(bar.width) * complete / rows.len();
    f.render_widget(
        Line::from(vec![
            "━".repeat(filled).fg(theme.highlight),
            "─".repeat(usize::from(bar.width) - filled).fg(theme.muted),
        ]),
        bar,
    );
    let funded = rows
        .iter()
        .filter(|r| matches!(r.state, Funded | Partial))
        .count();
    let errors = rows
        .iter()
        .filter(|r| matches!(r.state, Failed | Partial))
        .count();
    f.render_widget(
        Line::from(vec![
            format!("{done}/{total} checks").fg(theme.muted),
            format!("   {funded} funded").fg(theme.success),
            format!("   {errors} with errors").fg(if errors > 0 {
                theme.failure
            } else {
                theme.muted
            }),
        ]),
        counts,
    );

    let stride = if grid.height >= 15 { 2 } else { 1 };
    let spinner = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    for (i, row) in rows.iter().enumerate() {
        let col = i as u16 % 4;
        let x = grid.x + grid.width * col / 4;
        let width = grid.x + grid.width * (col + 1) / 4 - x;
        let y = grid.y + i as u16 / 4 * stride;
        let cell = Rect::new(x, y, width, 1);
        let (icon, color) = match row.state {
            Queued => ("·", theme.muted),
            Fetching => (spinner[tick % spinner.len()], theme.highlight),
            Funded => ("✓", theme.success),
            Empty => ("○", theme.muted),
            Failed => ("✗", theme.failure),
            Partial => ("!", theme.accent),
        };
        let n = row.network;
        let name = if width <= 12 {
            match n.slug {
                "hypercore" => "HyperCore".to_string(),
                "hyperevm" => "HyperEVM".to_string(),
                "robinhood" => "Robinhood".to_string(),
                _ => n.slug.to_ascii_uppercase(),
            }
        } else if n.name.len() + 4 <= usize::from(width) {
            n.name.to_owned()
        } else {
            n.slug.to_ascii_uppercase()
        };
        let mut line = Line::from(vec![
            icon.fg(color).bold(),
            " ".into(),
            name.fg(if row.state == Queued {
                theme.muted
            } else {
                theme.text
            }),
        ]);
        if row.state == Fetching && row.total > 1 && line.width() + 5 <= usize::from(width) {
            line.push_span(format!(" {}/{}", row.done, row.total).fg(color));
        }
        f.render_widget(
            line.bg(if row.state == Fetching {
                theme.panel
            } else {
                theme.background
            }),
            cell,
        );
    }
}

fn address_review(f: &mut Frame, area: Rect, theme: &Theme, r: &Recovery) {
    let targets = r.targets();
    let networks = targets
        .chunk_by(|a, b| a.network.slug == b.network.slug)
        .count();
    let [heading, scope, content] = Layout::vertical([Length(1), Length(2), Min(0)]).areas(area);
    let details = r.step == Step::Details;
    f.render_widget(
        Line::from(if details {
            "Balance and price providers"
        } else {
            "Verify addresses"
        })
        .bold(),
        heading,
    );
    let indicator = if details {
        Line::from(format!("Check {} / {}", r.cursor + 1, targets.len())).fg(theme.highlight)
    } else {
        Line::from(" Index 0 ".bg(theme.highlight).fg(theme.background).bold())
    };
    let right = Rect::new(
        heading.right() - indicator.width() as u16,
        heading.y,
        indicator.width() as u16,
        1,
    );
    f.render_widget(indicator, right);
    f.render_widget(
        Line::from(format!(
            "{} checks · {networks} networks · Index 0",
            targets.len()
        ))
        .fg(theme.muted),
        scope,
    );
    if details {
        let c = &targets[r.cursor];
        let n = c.network;
        let (primary, backup) = n.balance_providers();
        let mut lines = vec![
            Line::from(vec![
                format!(" {} ", n.symbol)
                    .bg(theme.highlight)
                    .fg(theme.background)
                    .bold(),
                format!("  {}", n.name).bold(),
            ]),
            Line::from(c.path.as_str()).fg(theme.muted),
            Line::from(c.address.as_str()).fg(theme.highlight),
            Line::raw(""),
            Line::from(vec!["Primary  ".fg(theme.muted), primary.into()]),
        ];
        if let Some(host) = backup {
            lines.push(Line::from(vec!["Fallback ".fg(theme.muted), host.into()]));
        }
        lines.push(Line::from(portfolio_scope(n)).fg(theme.muted));
        if n.slug == "near" {
            lines.push(
                Line::from(format!("FullAccess via {}", mnyawa_chains::FASTNEAR_RPC))
                    .fg(theme.highlight),
            );
        }

        f.render_widget(
            Paragraph::new(lines).wrap(Wrap { trim: false }).block(
                Block::default()
                    .bg(theme.panel)
                    .borders(Borders::LEFT)
                    .border_style(theme.accent)
                    .padding(Padding::horizontal(1)),
            ),
            content,
        );
        return;
    }
    let spacious = content.height >= 12;
    let stride = if spacious { 4 } else { 3 };
    for (i, c) in r.preview().iter().enumerate() {
        let n = c.network;
        let panel = Rect::new(
            content.x,
            content.y + i as u16 * stride,
            content.width,
            stride - 1,
        );
        let block = Block::default()
            .bg(theme.panel)
            .borders(Borders::LEFT)
            .border_style(theme.accent)
            .padding(Padding::left(1));
        let inner = block.inner(panel);
        f.render_widget(block, panel);
        let [header, address, providers] =
            Layout::vertical([Length(1), Length(1), Min(0)]).areas(inner);
        let label = if n.slug == "btc" {
            "Bitcoin · SegWit"
        } else {
            n.name
        };
        let [name, path] =
            Layout::horizontal([Min(1), Length(c.path.len() as u16 + 1)]).areas(header);
        f.render_widget(
            Line::from(vec![
                format!(" {} ", n.symbol)
                    .fg(theme.background)
                    .bg(theme.highlight)
                    .bold(),
                format!("  {label}").bold(),
            ]),
            name,
        );
        f.render_widget(Line::from(c.path.as_str()).fg(theme.muted), path);
        f.render_widget(Line::from(c.address.as_str()).fg(theme.text), address);
        if spacious {
            let (primary, backup) = n.balance_providers();
            let mut hosts = Line::from(primary);
            if let Some(host) = backup {
                let extra = format!("  ·  Fallback {host}");
                if hosts.width() + extra.len() <= providers.width as usize {
                    hosts.push_span(extra)
                }
            }
            f.render_widget(hosts.fg(theme.muted), providers);
        }
    }
}

const SEED_WALLET: &str = "Seed Phrase Wallet";
const WATCH_WALLET: &str = "Watch Only Wallet";

impl App {
    fn wallet_label(&self, p: &Profile, entry: Option<Entry>) -> &'static str {
        let seed = match self.screen {
            Screen::Recovery => true,
            Screen::Source => self.seed_source(),
            Screen::Wallets | Screen::RenameWallet | Screen::DeleteWallet => {
                let Some(Entry::Wallet(group, name, _)) = entry else {
                    return "";
                };
                p.is_seed_wallet((group, name))
            }
            Screen::Networks | Screen::Address | Screen::Review => {
                p.is_seed_wallet((&self.group, &self.wallet))
            }
            Screen::Wallet | Screen::AddGroup | Screen::RenameGroup | Screen::DeleteGroup => {
                return "";
            }
            _ => {
                let Some(account) = p.accounts().get(self.account) else {
                    return "";
                };
                p.is_seed_wallet(account.location())
            }
        };
        if seed { SEED_WALLET } else { WATCH_WALLET }
    }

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
                    (if self.monitor_open || self.details.is_some() {
                        " Back"
                    } else {
                        " Quit"
                    })
                    .into(),
                ]))
                .wrap(Wrap { trim: true }),
                area,
            );
            return;
        }
        if self.screen == Screen::Home
            && !self.monitor_open
            && let Some(view) = &self.details
        {
            view.draw(
                f,
                &p.accounts()[self.account],
                self.token,
                theme,
                &self.message,
            );
            return;
        }
        if self.monitor_open
            && let Some(job) = &self.monero
        {
            monitor::draw(f, &job.details(), theme);
            return;
        }
        if self.screen == Screen::Recovery && self.recovery.step == Step::MoneroConfirm {
            confirmation::monero(f, self.recovery.monero_plan(), theme);
            return;
        }
        if self.screen == Screen::Token
            && let Some(preview) = &self.form.preview
        {
            confirmation::token(
                f,
                &p.accounts()[self.account],
                preview.token(),
                &self.form,
                &self.message,
                theme,
            );
            return;
        }
        let width = area.width.min(92);
        let mut pane = Rect::new((area.width - width) / 2 + 2, 1, width - 4, area.height - 2);
        let status_height = if self.screen == Screen::Home && !p.accounts().is_empty() {
            let side = if area.width >= 96 { 4 } else { 2 };
            let bottom = u16::from(area.height >= 24);
            pane = Rect::new(
                area.x + side,
                area.y + 1,
                area.width - 2 * side,
                area.height - 1 - bottom,
            );
            u16::from(
                !self.message.is_empty()
                    || matches!(
                        p.accounts()[self.account].monero_status(),
                        ScanStatus::Failed(_)
                    ),
            )
        } else if self.screen == Screen::Themes {
            1
        } else {
            3
        };
        let header_height =
            if self.screen == Screen::Themes || (pane.height == 20 && status_height <= 1) {
                1
            } else {
                2
            };
        let tree = if matches!(
            self.screen,
            Screen::Wallets | Screen::RenameWallet | Screen::DeleteWallet | Screen::RenameGroup
        ) {
            self.tree(p)
        } else {
            Vec::new()
        };
        let entry = tree.get(self.cursor).copied();
        let mut hints = shortcuts(
            self.screen,
            entry,
            p.accounts().is_empty(),
            pane.width.into(),
            theme,
        );
        if self.screen == Screen::Home && self.token.is_some() {
            hints = vec![
                Line::from(if p.accounts()[self.account].chain().slug == "hypercore" {
                    "[↑↓] Row  ·  Auto-tracked balance"
                } else {
                    "[↑↓] Row  [c] Copy ID  [d] Remove token"
                })
                .fg(theme.highlight),
                Line::from("[Enter] Details [r] Refresh Wallet [w] Wallets").fg(theme.highlight),
            ];
        }
        if self.screen == Screen::Home && !p.accounts().is_empty() {
            let visibility = if self.hidden { "Show" } else { "Hide" };
            let account = &p.accounts()[self.account];
            let fold = if account.tokens_collapsed() {
                "Show"
            } else {
                "Fold"
            };
            let mut line = format!("[/] Find [h] {visibility} [R] Refresh row");
            if !account.tokens().is_empty() {
                line.push_str(&format!(" [Space] {fold}"));
            }
            hints.push(Line::from(line).fg(theme.highlight));
        }
        if self.screen == Screen::Token {
            let hint = if self.form.lookup.is_some() {
                "[Esc] Cancel lookup"
            } else {
                "[Enter] Look up  [Ctrl+U] Clear  [Esc] Cancel"
            };
            hints = vec![Line::from(hint).fg(theme.highlight)];
        }
        if self.screen == Screen::Wallets
            && let Some(Entry::Wallet(g, w, _)) = entry
            && p.is_seed_wallet((g, w))
        {
            hints
                .push(Line::from("[x] Export seed phrase · Password required").fg(theme.highlight));
        }
        if self.screen == Screen::Names {
            let hint = match (&self.name_lookup, &self.name_review) {
                (Some(_), _) => "[Esc] Cancel lookup",
                (_, Some(r)) if !r.entries().is_empty() => {
                    "[↑↓] Review   [s] Save all names   [Esc] Back"
                }
                (_, Some(_)) => "[Esc] Back",
                _ => "[y] Check names   [Esc] Back",
            };
            hints = vec![Line::from(hint).fg(theme.highlight)];
        }
        if self.screen == Screen::Recovery {
            let hint = match self.recovery.step {
                Step::Export => "[Enter] Unlock   [Ctrl+U] Clear   [Esc] Back",
                Step::Backup if self.recovery.creating_seed => "[u] Reveal words   [Esc] Cancel",
                Step::Revealed if self.recovery.creating_seed => {
                    "[u] Mask   [Enter] Verify   [Esc] Cancel"
                }
                Step::VerifyBackup => "[Enter] Save   [Tab] Review   [Esc] Cancel",
                Step::Backup => "[u] Unmask   [c] Copy   [Esc] Lock",
                Step::Revealed => "[u] Mask   [c] Copy   [Esc] Lock",
                Step::ConfirmCopy => "[y] Copy phrase   [n] Cancel   [Esc] Lock",
                Step::Preview => "[Tab] All checks & providers",
                Step::Details => "[↑↓] Check   [PgUp/PgDn] Jump   [Tab] Back",
                Step::PickContract => "[↑↓] Contract   [Enter] Select   [Esc] Back",
                Step::MoneroConfirm => unreachable!("Dedicated scan confirmation"),
                Step::Scanning => "[Esc] Cancel · active requests may finish",
                Step::Overview => "[Enter] Details   [s] Save funded   [Esc] Exit",
                Step::Results => "[↑↓] Review  [Tab] Grid  [s] Save  [Esc] Exit",
                Step::Proof => "[Esc] Close",
                Step::Authorize => "[Enter] Sign   [Ctrl+U] Clear   [Esc] Cancel",
                _ => "[Enter] Next   [Ctrl+U] Clear   [Esc] Cancel",
            };
            hints = vec![Line::from(hint).fg(theme.highlight)];
            if matches!(self.recovery.step, Step::Preview | Step::Details) {
                hints.push(
                    Line::from("[y] Scan all networks  [e] Save offline [Esc]").fg(theme.highlight),
                );
            }
            if matches!(self.recovery.step, Step::Overview | Step::Results) {
                hints.push(Line::from("[e] Save wallet without accounts").fg(theme.highlight));
            }
            if self.recovery.step == Step::Words {
                hints.insert(
                    0,
                    Line::from("[Space] Next word   [Backspace] Erase").fg(theme.highlight),
                );
            }
        }
        let [head, body, status, keys] = Layout::vertical([
            Length(header_height),
            Min(0),
            Length(status_height),
            Length(
                hints
                    .len()
                    .max(if self.screen == Screen::Themes { 1 } else { 2 }) as u16,
            ),
        ])
        .areas(pane);
        let header = Line::from(vec![
            " Mnyala Wallet "
                .fg(theme.background)
                .bg(theme.accent)
                .bold(),
            " ".into(),
            self.wallet_label(p, entry).fg(theme.muted),
        ]);
        let header_width = header.width();
        f.render_widget(header, head);
        match self.screen {
            Screen::Search => {
                let [prompt, items] = Layout::vertical([Length(2), Min(1)]).areas(body);
                let query = self
                    .filter
                    .chars()
                    .skip(
                        self.filter
                            .len()
                            .saturating_sub(usize::from(body.width).saturating_sub(10)),
                    )
                    .collect::<String>();
                f.render_widget(
                    Line::from(format!("Search  {query}▏")).fg(theme.highlight),
                    prompt,
                );
                let rows = self
                    .holdings(p)
                    .into_iter()
                    .map(|(_, _, text)| text)
                    .collect::<Vec<_>>();
                if rows.is_empty() {
                    f.render_widget(Line::from("No matching holdings"), items);
                } else {
                    list(f, items, rows, self.cursor, theme);
                }
            }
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
                        (if p.wallets().is_empty() {
                            "  ›  Create wallet  "
                        } else {
                            "  ›  Open Wallets  "
                        })
                        .bg(theme.highlight)
                        .fg(theme.background)
                        .bold(),
                    )
                    .centered(),
                    action,
                );
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from(format!("Group · {}", self.location(p).0)),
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
                let cached = members.iter().flatten().any(|&i| {
                    let a = &p.accounts()[i];
                    a.cached()
                        || a.tokens()
                            .iter()
                            .any(|t| t.cached_balance() || t.cached_price())
                });
                let mut summary = vec![Line::from(vec![
                    group.fg(theme.muted),
                    "  /  ".fg(theme.accent),
                    wallet.fg(theme.text).bold(),
                    (if cached {
                        " · ~ cached"
                    } else {
                        "  ·  24h change"
                    })
                    .fg(theme.muted),
                ])];
                let prefix = if cached && total.is_some() { "~" } else { "" };
                let mut value = Line::from(
                    format!(
                        "Total Portfolio  {prefix}{}",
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
                if self.hidden {
                    summary.truncate(1);
                    summary.push(Line::from("Total Portfolio  ••••").fg(theme.highlight));
                }
                let content_height = summary
                    .iter()
                    .map(|line| line.width().div_ceil(inner_width) as u16)
                    .sum::<u16>();
                let a = &p.accounts()[self.account];
                let n = a.chain();
                let token = self.token.map(|i| &a.tokens()[i]);
                let balance_age = token
                    .map_or_else(|| a.balance(), |t| t.balance())
                    .map_or_else(|| "—".into(), |(_, t)| crate::age(t));
                let price_age = token
                    .map_or_else(|| a.price(), |t| t.price())
                    .map_or_else(|| "—".into(), |(_, t)| crate::age(t));
                let scanning = self.monero.as_ref().and_then(|job| job.index(p));
                let heading = if let Some(t) = token
                    && let Some(kind) = t.hyper_kind()
                {
                    format!(" Hyperliquid · {kind} · {} ", t.symbol())
                } else if let Some(t) = token {
                    let standard = super::tokens::standard(n.slug);
                    let symbol = t.symbol();
                    let decimals = t.decimals();
                    let heading =
                        format!(" {} · {symbol} · {standard} · {decimals} decimals ", n.name);
                    if heading.chars().count() > usize::from(body.width) - 2 {
                        format!(" {} · {symbol} · {standard} · {decimals} dec ", n.slug)
                    } else {
                        heading
                    }
                } else if scanning == Some(self.account) {
                    monero_heading(self.monero.as_ref().and_then(|job| job.blocks()))
                } else if let Some(contract) = a.candidate().and_then(|c| c.contract()) {
                    format!(" {} · {} ", n.name, contract.label())
                } else if members[pos].len() > 1 {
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
                let inset = if body.width >= 88 {
                    2
                } else {
                    u16::from(token.is_none() || body.width >= 48)
                };
                let block = Block::bordered()
                    .bg(theme.panel)
                    .border_style(theme.accent)
                    .title(Line::from(heading).fg(theme.highlight).bold())
                    .title_bottom(
                        Line::from(format!(" Balance {balance_age} · Price {price_age} "))
                            .fg(theme.text),
                    )
                    .padding(Padding::horizontal(inset));
                let width = usize::from(block.inner(body).width);
                let mut scope = if n.slug == "xmr" {
                    match a.monero_status() {
                        ScanStatus::Idle => {
                            Line::from("Idle · [m] Scan · [r] Price").fg(theme.muted)
                        }
                        ScanStatus::Active => {
                            let details = self
                                .monero
                                .as_ref()
                                .map(|job| job.details())
                                .unwrap_or_default();
                            Line::from(monitor::summary(&details, width)).fg(theme.pending)
                        }
                        ScanStatus::Paused => Line::from("Paused · [m] Resume").fg(theme.highlight),
                        ScanStatus::Failed(_) => {
                            Line::from("Scan failed · [m] Retry").fg(theme.failure)
                        }
                        ScanStatus::Complete => {
                            Line::from("Complete · Primary only · [m] Scan").fg(theme.success)
                        }
                    }
                } else {
                    let scope = if width < 47 && a.can_find_names() {
                        "NEAR"
                    } else if width < 47 && n.supports_tokens() && n.stake_link().is_some() {
                        "Native"
                    } else {
                        portfolio_scope(n)
                    };
                    Line::from(scope).fg(theme.muted)
                };
                if n.supports_tokens() {
                    scope.push_span("   [a] Add Token".fg(theme.highlight).bold());
                }
                if n.stake_link().is_some() {
                    scope.push_span("   [s] Stake link".fg(theme.highlight).bold());
                }
                if a.can_find_names() {
                    scope.push_span("   [n] Names".fg(theme.highlight).bold());
                }
                let mut details = if self.hidden {
                    vec![Line::from("Balances and addresses hidden")]
                } else if let Some(t) = token {
                    let mut lines: Vec<_> = t
                        .id()
                        .as_bytes()
                        .chunks(width)
                        .map(|part| {
                            Line::from(String::from_utf8_lossy(part).into_owned())
                                .fg(theme.highlight)
                        })
                        .collect();
                    let amount = t
                        .balance()
                        .map_or_else(|| "Balance unavailable".into(), |b| b.0);
                    for chunk in amount.as_bytes().chunks(width) {
                        lines.push(Line::from(String::from_utf8_lossy(chunk).into_owned()).bold());
                    }
                    lines
                } else {
                    let mut details = vec![scope];
                    for (i, part) in a.address().as_bytes().chunks(width - 9).enumerate() {
                        let label = if i == 0 { "Address  " } else { "         " };
                        details.push(Line::from(vec![
                            label.fg(theme.highlight),
                            std::str::from_utf8(part)
                                .expect("ASCII watch address")
                                .bold(),
                        ]));
                    }
                    details
                };
                details.extend(asset_providers(a, self.token, width, theme));
                let info_height = details.len() as u16 + 2;
                // Allow for wrapped addresses and provider lines before spending space on padding.
                let available = body.height.saturating_sub(content_height + info_height);
                let pad = u16::from(area.height >= 24 && available >= 9);
                let gap = u16::from(area.height >= 24 && available >= 9);
                let detail_pad = u16::from(available >= 13);
                let panel = portfolio_panel(theme, pad);
                let block = block.padding(Padding::new(inset, inset, detail_pad, detail_pad));
                let [title, _, rows, _, info] = Layout::vertical([
                    Length(content_height + 2 * pad),
                    Length(gap),
                    Min(2),
                    Length(gap),
                    Length(info_height + 2 * detail_pad),
                ])
                .areas(body);
                let count = format!("{}/{}", pos + 1, members.len());
                let full = format!("Account {count}");
                let room = usize::from(head.width).saturating_sub(header_width + 1);
                let counter = if full.len() <= room { full } else { count };
                if counter.len() <= room {
                    f.render_widget(Line::from(counter.fg(theme.muted)).right_aligned(), head);
                }
                f.render_widget(
                    Paragraph::new(summary)
                        .block(panel)
                        .wrap(Wrap { trim: false }),
                    title,
                );
                portfolio(f, rows, p, &members, self, scanning, theme);
                f.render_widget(Paragraph::new(details).block(block), info);
            }
            Screen::Themes => {
                let visible = usize::from(body.height.saturating_sub(18)).clamp(4, PAIRS.len());
                let [title, choices, sample] =
                    Layout::vertical([Length(1), Length(visible as u16), Min(11)]).areas(body);
                let row = self.cursor / 2;
                let mode = self.cursor % 2;
                let offset = self
                    .theme_offset
                    .get()
                    .clamp(row.saturating_sub(visible - 2), row.saturating_sub(1))
                    .min(PAIRS.len() - visible);
                self.theme_offset.set(offset);
                f.render_widget(
                    Line::from(format!("Choose theme  {}/{}", row + 1, PAIRS.len())).bold(),
                    title,
                );
                let tab = |index: usize| {
                    let name = format!(" {} ", PAIRS[row][index].mode_name());
                    if mode == index {
                        name.fg(theme.background).bg(theme.highlight).bold()
                    } else {
                        name.fg(theme.muted).bg(theme.panel)
                    }
                };
                f.render_widget(Line::from(vec![tab(0), tab(1)]).right_aligned(), title);
                let mut lines = Vec::new();
                for (i, pair) in PAIRS.iter().enumerate().skip(offset).take(visible) {
                    let item = &pair[mode];
                    let active = i == row;
                    let marker = if active { " › " } else { "   " };
                    let saved = if self.theme == i * 2 + mode {
                        "✓"
                    } else {
                        " "
                    };
                    let line = Line::from(vec![
                        format!("{marker}{:<13} {saved} ", item.name).into(),
                        " ▀ ".fg(item.highlight).bg(item.background),
                        format!(" {}", item.description).into(),
                    ]);
                    lines.push(if active {
                        line.bg(theme.highlight).fg(theme.background).bold()
                    } else {
                        line
                    });
                }
                f.render_widget(Paragraph::new(lines), choices);
                theme_preview(f, sample, theme);
            }
            Screen::Wallets => {
                let [title, rows] = Layout::vertical([Length(2), Min(1)]).areas(body);
                f.render_widget(Line::from("Wallet Management").bold(), title);
                let width = usize::from(rows.width.saturating_sub(3));
                let items = tree
                    .into_iter()
                    .map(|row| match row {
                        Entry::NewGroup => Line::from("+ New group").fg(theme.accent).bold(),
                        Entry::NewWallet(_) => Line::from("  └─ + New wallet").fg(theme.accent),
                        Entry::Group(g, count) => {
                            let arrow = if self.collapsed.contains(g) {
                                "▸"
                            } else {
                                "▾"
                            };
                            let label = format!("{arrow} {g}");
                            let gap = width
                                .saturating_sub(label.chars().count() + count.to_string().len());
                            Line::from(format!("{label}{:gap$}{count}", ""))
                                .bold()
                                .bg(theme.group_row)
                        }
                        Entry::Wallet(g, w, account) => {
                            let kind = if p.is_seed_wallet((g, w)) {
                                "Seed phrase"
                            } else if account.is_none() {
                                "Empty"
                            } else {
                                "Watch only"
                            };
                            let active = account.is_some() && self.location(p) == (g, w);
                            let gap = width.saturating_sub(5 + 19 + 7);
                            Line::from(vec![
                                "  ├─ ".fg(theme.muted),
                                format!("{w:<19}").into(),
                                format!("{kind:<gap$}").fg(theme.muted),
                                if active {
                                    " Active".fg(theme.accent).bold()
                                } else {
                                    "".into()
                                },
                            ])
                        }
                    })
                    .collect::<Vec<_>>();
                list(f, rows, items, self.cursor, theme);
            }
            Screen::DeleteWallet => {
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from("Delete empty wallet?").fg(theme.danger).bold(),
                        Line::raw(""),
                        Line::from(format!("{}  /  {}", self.group, self.wallet)).bold(),
                        Line::raw("The group and any encrypted vault stay on this device."),
                    ])
                    .wrap(Wrap { trim: false }),
                    body,
                );
            }
            Screen::RenameWallet => {
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from("Edit wallet").bold(),
                        Line::from(format!("Group · {}", self.group)).fg(theme.muted),
                        Line::raw(""),
                        Line::raw("Wallet name"),
                        Line::from(format!("{}▏", self.wallet)).fg(theme.highlight),
                        Line::from(format!(
                            "Up to {NAME_LIMIT} characters · A–Z, a–z, 0–9, ._-"
                        ))
                        .fg(theme.muted),
                        Line::raw(""),
                        Line::raw("Applies to all accounts in this wallet."),
                    ])
                    .wrap(Wrap { trim: false }),
                    body,
                );
            }
            Screen::DeleteGroup => {
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from("Delete empty group?").fg(theme.danger).bold(),
                        Line::raw(""),
                        Line::from(self.group.as_str()).bold(),
                        Line::raw("Remove this group from this device."),
                    ]),
                    body,
                );
            }
            Screen::AddGroup | Screen::RenameGroup => {
                let editing = self.screen == Screen::RenameGroup;
                let (title, context) = if editing {
                    (
                        "Edit group",
                        format!(
                            "Current group · {}",
                            match entry {
                                Some(Entry::Group(name, _)) => name,
                                _ => "",
                            }
                        ),
                    )
                } else {
                    ("Add group", "Create an empty group on this device.".into())
                };
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from(title).bold(),
                        Line::from(context).fg(theme.muted),
                        Line::raw(""),
                        Line::raw("Group name"),
                        Line::from(format!("{}▏", self.group)).fg(theme.highlight),
                        Line::from(format!(
                            "Up to {NAME_LIMIT} characters · A–Z, a–z, 0–9, ._-"
                        ))
                        .fg(theme.muted),
                        Line::raw(""),
                        Line::raw(if editing {
                            "Applies to every wallet in this group."
                        } else {
                            "Open the group to create a wallet."
                        }),
                    ])
                    .wrap(Wrap { trim: false }),
                    body,
                );
            }
            Screen::Wallet => {
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from("Create wallet").bold(),
                        Line::from(format!("Group · {}", self.group)).fg(theme.muted),
                        Line::raw(""),
                        Line::raw("Wallet name"),
                        Line::from(format!("{}▏", self.wallet)).fg(theme.highlight),
                        Line::raw("Leave blank for Watch Only or BIP39"),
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
            Screen::Recovery if matches!(self.recovery.step, Step::Preview | Step::Details) => {
                address_review(f, body, theme, &self.recovery);
                if self.message.is_empty() {
                    f.render_widget(
                        Paragraph::new(vec![
                            Line::from("NEAR public key → api.fastnear.com · 8 max")
                                .fg(theme.muted),
                            if self.recovery.step == Step::Details {
                                let n = self.recovery.targets()[self.recovery.cursor].network;
                                let (primary, backup) = n.price_providers();
                                Line::from(format!("Funded   {primary} → {backup}")).fg(theme.muted)
                            } else {
                                Line::from("TON ×2 · Starknet ×3 · XMR separate").fg(theme.muted)
                            },
                            Line::from("Providers can link public addresses.").fg(theme.accent),
                        ]),
                        status,
                    );
                }
            }
            Screen::Recovery if matches!(self.recovery.step, Step::Scanning | Step::Overview) => {
                scan_grid(
                    f,
                    body,
                    theme,
                    &self.recovery.progress(),
                    self.recovery.tick,
                );
                if self.message.is_empty() {
                    let note = if self.recovery.step == Step::Scanning {
                        "· Queued    ⠋ Fetching    ○ No balance"
                    } else {
                        "○ No balance   [s] Fetches USD prices + 24h"
                    };
                    f.render_widget(
                        Paragraph::new(vec![
                            Line::from(note).fg(theme.muted),
                            Line::from(vec![
                                "✓ Funded   ".fg(theme.success),
                                "✗ Failed   ".fg(theme.failure),
                                "! Funded + errors".fg(theme.accent),
                            ]),
                        ]),
                        status,
                    );
                }
            }
            Screen::Recovery if self.recovery.backup_phrase().is_some() => {
                let r = &self.recovery;
                let phrase = r.backup_phrase().unwrap();
                let warning = if r.creating_seed {
                    "Test only. Stop recording. Write all words\nin order. Verify your backup before saving."
                } else if r.step == Step::ConfirmCopy {
                    "Copy all words to the system clipboard?\nApps and clipboard history may retain them."
                } else {
                    "Keep these words private. Write them down\nin order. Terminal recordings may retain them."
                };
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from(format!("{} / {}", self.group, self.wallet)).bold(),
                        Line::from(format!("Seed phrase · {} words", phrase.word_count()))
                            .fg(theme.highlight),
                    ]),
                    body,
                );
                f.render_widget(
                    Paragraph::new(warning).fg(theme.accent),
                    Rect::new(body.x, body.y + 2, body.width, 2),
                );
                let columns = if body.width >= 64 { 4 } else { 3 };
                let width = body.width / columns;
                for (i, word) in phrase.words().enumerate() {
                    let i = i as u16;
                    let cell = Rect::new(
                        body.x + i % columns * width,
                        body.y + 4 + i / columns,
                        width - 1,
                        1,
                    );
                    let value = if r.step == Step::Revealed {
                        word
                    } else {
                        "••••"
                    };
                    let line = Line::from(vec![
                        format!(" {:>2} ", i + 1).fg(theme.muted),
                        value.fg(theme.text),
                    ])
                    .bg(theme.panel);
                    f.render_widget(line, cell);
                }
            }
            Screen::Recovery if self.recovery.step == Step::Words => {
                word_grid(f, body, theme, self.recovery.word_grid());
            }
            Screen::Recovery if self.recovery.step == Step::PickContract => {
                let n = self.selected(p);
                let options = mnyawa_chains::recovery::contracts(n);
                let mut lines = vec![
                    Line::from(format!("{} · Choose contract", n.name)).bold(),
                    Line::raw(""),
                ];
                for (i, c) in options.iter().enumerate() {
                    lines.push(if self.recovery.cursor == i {
                        Line::from(format!(" › {} ", c.label()))
                            .bg(theme.highlight)
                            .fg(theme.background)
                            .bold()
                    } else {
                        Line::from(format!("   {}", c.label()))
                    });
                }
                lines.push(Line::raw(""));
                lines.push(Line::from("Each contract has its own address.").fg(theme.muted));
                lines.push(Line::from("Verify it against your source wallet.").fg(theme.muted));
                f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), body);
            }
            Screen::Recovery => {
                let body = if let Some((label, empty)) = self.recovery.password_prompt() {
                    let [field, _, details] =
                        Layout::vertical([Length(3), Length(1), Min(0)]).areas(body);
                    let input = if empty {
                        " ▏ Type password here".fg(theme.text)
                    } else {
                        " •••• ▏".fg(theme.highlight).bold()
                    };
                    let border = Block::bordered()
                        .title(
                            format!(" {label} ")
                                .bg(theme.highlight)
                                .fg(theme.background)
                                .bold(),
                        )
                        .border_style(theme.highlight)
                        .bg(theme.panel);
                    f.render_widget(Paragraph::new(input).block(border), field);
                    details
                } else {
                    body
                };
                let mut text = self.recovery.lines(p, self.account);
                if self.recovery.step == Step::Export {
                    text = format!("{} / {}\n{text}", self.group, self.wallet);
                }
                if self.recovery.step == Step::Derive {
                    let n = self.selected(p);
                    let variant = mnyawa_chains::recovery::contracts(n)
                        .get(self.recovery.cursor)
                        .map_or_else(String::new, |c| format!(" · {}", c.label()));
                    text = format!(
                        "{}  /  {}\nAdd {} account{variant}\n\n{text}",
                        self.group, self.wallet, n.name
                    );
                }
                f.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), body);
            }
            Screen::Source => {
                let option = |idx, label: &str| {
                    if self.cursor == idx {
                        Line::from(format!(" › {label} "))
                            .bg(theme.highlight)
                            .fg(theme.background)
                            .bold()
                    } else {
                        Line::from(format!("   {label}"))
                    }
                };
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from(format!("{}  /  {}", self.group, self.source_name())).bold(),
                        Line::raw(""),
                        Line::raw("Wallet source"),
                        option(0, "Create Seed Phrase Wallet"),
                        option(1, "Import Seed Phrase Wallet"),
                        option(2, WATCH_WALLET),
                        option(3, "Empty watch wallet"),
                        Line::from("   Private Key Wallet · Unavailable").fg(theme.muted),
                        Line::raw(""),
                        Line::raw(match self.cursor {
                            0 => "Generate 12 words offline. Test only. Never deposit funds.",
                            1 => "BIP39 · Test phrases only. Offline proofs only.",
                            2 => "Import one public address.",
                            _ => "Save now. Open the wallet to add an address.",
                        }),
                    ])
                    .wrap(Wrap { trim: false }),
                    body,
                );
            }
            Screen::Networks => {
                let results = self.results(p);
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
                    .map_or("No match. Backspace to edit.", |n| {
                        if p.is_seed_wallet((&self.group, &self.wallet)) {
                            if n.slug == "xmr" {
                                "Manual scan · primary address only"
                            } else if !mnyawa_chains::recovery::contracts(n).is_empty() {
                                "Choose a contract before unlocking."
                            } else if mnyawa_chains::recovery::supports_derivation(n) {
                                "Unlock to derive a receiving address."
                            } else {
                                "BIP39 unavailable. Use a watch wallet."
                            }
                        } else {
                            portfolio_scope(n)
                        }
                    });
                f.render_widget(
                    Paragraph::new(text)
                        .wrap(Wrap { trim: true })
                        .fg(theme.muted),
                    scope,
                );
            }
            Screen::Address => {
                let n = self.selected(p);
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from(format!("{} · {}", n.name, n.symbol)).bold(),
                        Line::from(n.account_type()).fg(theme.highlight),
                        Line::from(portfolio_scope(n)).fg(theme.muted),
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
            Screen::Stake | Screen::ReviewStake => {
                let a = &p.accounts()[self.account];
                let n = a.chain();
                let (label, host) = n.stake_link().unwrap();
                let review = self.screen == Screen::ReviewStake;
                let mut lines = vec![
                    Line::from(format!("{}  /  Native staking", n.name)).bold(),
                    Line::from(a.address()).fg(theme.muted),
                    Line::raw(""),
                ];
                if !a.stake_id().is_empty() && (!review || self.address.is_empty()) {
                    lines.push(Line::from("Current link").fg(theme.muted));
                    lines.push(Line::from(a.stake_id()));
                }
                if review && self.address.is_empty() {
                    lines.push(
                        Line::from("Remove this link and its saved balance?")
                            .fg(theme.danger)
                            .bold(),
                    );
                    lines.push(Line::from("Funds stay on-chain."));
                } else {
                    lines.extend([
                        Line::from(label).bold(),
                        Line::from(format!("{}{}", self.address, if review { "" } else { "▏" }))
                            .fg(theme.highlight),
                        Line::raw(""),
                        Line::from(format!("Provider  {host}")).bold(),
                        Line::from("Allow lookups on open, switch and refresh?"),
                        Line::from(if matches!(n.slug, "pol" | "strk" | "ton") {
                            "Sends the contract and your address."
                        } else {
                            "Sends the public ID."
                        }),
                        Line::from("Saved locally in plaintext. Verify ownership.").fg(theme.muted),
                    ]);
                    if !a.stake_id().is_empty() && !review {
                        lines.insert(3, Line::from("Replace ID or leave blank to unlink.").bold());
                    }
                    if review && !a.stake_id().is_empty() {
                        lines.insert(2, Line::from("Replace current link?").fg(theme.highlight));
                    }
                }
                f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), body);
            }
            Screen::Token | Screen::RemoveToken => {
                let a = &p.accounts()[self.account];
                let n = a.chain();
                let mut lines = vec![
                    Line::from(n.name).bold(),
                    Line::from(a.address()).fg(theme.muted),
                ];
                if self.screen == Screen::RemoveToken {
                    let t = &a.tokens()[self.token.unwrap()];
                    lines.push(
                        Line::from(format!("Remove {} from this account?", t.symbol()))
                            .fg(theme.danger)
                            .bold(),
                    );
                    lines.push(Line::from(t.id()));
                    lines.push(Line::from("Only this token and its saved readings will be removed. Funds stay on-chain."));
                } else {
                    let kind = super::tokens::kind(n.slug);
                    let prompt = if n.slug == "near" {
                        format!("{kind} ID · e.g. wrap.near")
                    } else {
                        format!("{kind} address")
                    };
                    let (host, backup) = n.token_providers();
                    lines.extend([
                        Line::from(prompt).bold(),
                        Line::from(format!("{}▏", self.form.input)).fg(theme.highlight),
                        Line::from("Balance providers receive both addresses.").fg(theme.muted),
                        Line::from(backup.map_or_else(
                            || host.to_owned(),
                            |b| format!("{host} then {b} on failure"),
                        )),
                        Line::from(
                            "coins.llama.fi receives the network and token address for prices.",
                        ),
                        Line::from("Refreshes on wallet open and switch.").fg(theme.muted),
                    ]);
                    if self.form.lookup.is_some() {
                        lines.push(Line::from("Looking up token…").fg(theme.highlight));
                    }
                }
                f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), body);
            }
            Screen::Delete => {
                let [heading, details] = Layout::vertical([Length(1), Min(1)]).areas(body);
                f.render_widget(
                    Line::from("Delete account?").fg(theme.danger).bold(),
                    heading,
                );
                let summary = crate::deletion_summary(p, self.account).expect("selected account");
                f.render_widget(Paragraph::new(summary).wrap(Wrap { trim: true }), details);
            }
            Screen::Names => {
                let a = &p.accounts()[self.account];
                let mut lines = vec![
                    Line::from("NEAR · Linked names").bold(),
                    Line::from(format!("{} / {}", a.location().0, a.location().1)).fg(theme.muted),
                    Line::from(a.address()).fg(theme.highlight),
                    Line::raw(""),
                ];
                if let Some(r) = &self.name_review {
                    let count = r.entries().len();
                    lines.push(Line::from(format!(
                        "{count} new · {} empty or saved · {} failed",
                        r.skipped, r.failed
                    )));
                    if r.incomplete {
                        lines.push(Line::from("Name lookup incomplete.").fg(theme.failure));
                    }
                    if let Some(entry) = r.entries().get(self.cursor) {
                        lines.push(
                            Line::from(format!(
                                "Name {} of {count} · Full access verified",
                                self.cursor + 1
                            ))
                            .fg(theme.success),
                        );
                        lines.push(Line::from(entry.address()).fg(theme.highlight).bold());
                        let (amount, _) = entry.balance().expect("funded name");
                        lines.push(Line::from(format!(
                            "{} NEAR",
                            crate::compact_balance(&amount)
                        )));
                        lines.push(Line::from("Saved names are watch-only.").fg(theme.muted));
                    } else {
                        lines.push(Line::raw("No new funded names to save."));
                    }
                } else if self.name_lookup.is_some() {
                    lines.push(Line::raw("Checking linked names and balances…"));
                    lines.push(Line::from("The implicit address is saved.").fg(theme.muted));
                } else {
                    lines.extend([
                        Line::raw("Check up to 8 names for this public key?"),
                        Line::from("Names and balances · api.fastnear.com").fg(theme.highlight),
                        Line::from("Key verification · free.rpc.fastnear.com").fg(theme.highlight),
                        Line::raw("Providers can link these accounts."),
                        Line::raw("Review funded names before saving."),
                        Line::from(a.chain().price_host()).fg(theme.muted),
                    ]);
                }
                f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), body);
            }
            Screen::Review => {
                let n = self.selected(p);
                let (group, wallet) = (&self.group, &self.wallet);
                if n.slug == "near"
                    && mnyawa_chains::near::implicit(&self.address)
                    && self.message.is_empty()
                {
                    f.render_widget(
                        Paragraph::new(vec![
                            Line::from("Also check up to 8 names · api.fastnear.com")
                                .fg(theme.highlight),
                            Line::raw("Full access check · free.rpc.fastnear.com"),
                            Line::raw("Providers can link names to this public key."),
                        ]),
                        status,
                    );
                }
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from(format!("{group}  /  {wallet}")).fg(theme.muted),
                        Line::from(format!("Confirm import · {}", n.name)).bold(),
                        Line::from(
                            self.derived.as_ref().map_or_else(
                                || portfolio_scope(n),
                                |d| d.candidate().path.as_str(),
                            ),
                        )
                        .fg(theme.muted),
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
        if self.screen == Screen::Home
            && let Some(account) = p.accounts().get(self.account)
            && let ScanStatus::Failed(reason) = account.monero_status()
            && (self.message.is_empty() || self.message == reason)
        {
            f.render_widget(Line::from(reason).fg(theme.failure), status);
        } else if !self.message.is_empty() {
            f.render_widget(
                Paragraph::new(self.message.as_str())
                    .fg(theme.highlight)
                    .wrap(Wrap { trim: true }),
                status,
            );
        }
        f.render_widget(Paragraph::new(hints), keys);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monero_profile(dir: &std::path::Path) -> Profile {
        let address = mnyawa_chains::monero::Keys::cake(&[0; 16])
            .unwrap()
            .address();
        let profile = format!(
            r#"{{"version":12,"seeds":[{{"group":"Main","wallet":"Seed","salt":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}}],"accounts":[{{"group":"Main","wallet":"Seed","network":"xmr","address":"{address}","balance":{{"value":"1230000000000","time":1}},"origin":{{"salt":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],"path":"{}","monero":{{"index":{{"account":0,"subaddress":0}},"derivation":"CakeBip39","sealed":""}}}}}}]}}"#,
            mnyawa_chains::monero::PATH
        );
        std::fs::write(dir.join("watch.json"), profile).unwrap();
        Profile::open(dir).unwrap()
    }

    #[test]
    fn saved_monero_resumes_unless_restart_is_explicit() {
        use super::super::Key;
        let dir = tempfile::tempdir().unwrap();
        let mut p = monero_profile(dir.path());
        let mut app = App::default();
        app.key(Key::Char('m'), &mut p);
        assert!(app.recovery.step == Step::MoneroConfirm);
        for (w, h) in [(50, 21), (80, 24), (130, 40)] {
            let text = crate::tui::tests::render(&app, &p, w, h);
            for label in [
                "next unscanned block",
                "[r]",
                "Primary address only",
                "IP and block range",
                "plaintext",
                "encrypted",
                "locked funds",
                "mempool",
                "[y]",
                "[Esc]",
                mnyawa_chains::monero::NODE,
            ] {
                assert!(text.contains(label), "missing {label} at {w}");
            }
        }
        app.key(Key::Char('y'), &mut p);
        assert!(app.recovery.step == Step::MoneroUnlock);
        app.key(Key::Esc, &mut p);
        app.key(Key::Char('m'), &mut p);
        app.key(Key::Char('r'), &mut p);
        assert!(app.recovery.step == Step::MoneroHeight);
        app.input("42");
        app.key(Key::Enter, &mut p);
        let text = crate::tui::tests::render(&app, &p, 50, 21);
        assert!(text.contains("Restart from block 42") && text.contains("replaces saved progress"));
    }

    #[test]
    fn monero_monitor_escape_returns_to_portfolio() {
        use super::super::{Action, Key};
        let dir = tempfile::tempdir().unwrap();
        let mut p = monero_profile(dir.path());
        let mut app = App {
            monitor_open: true,
            ..Default::default()
        };
        assert!(matches!(app.key(Key::Esc, &mut p), Action::Stay));
        assert!(!app.monitor_open && app.screen == Screen::Home);
        app.key(Key::Char('s'), &mut p);
        assert!(!app.monitor_open);
    }

    #[test]
    fn monero_speed_fits_narrow_and_wide_details() {
        for width in [38, 76] {
            let line = monitor::summary(
                &mnyawa_wallet::watch::vault::monero::Details {
                    speed: 1234.56,
                    ..Default::default()
                },
                width,
            );
            assert!(line.chars().count() <= width);
            assert!(
                line.contains("1234.6 blocks/s")
                    && line.contains("[s]")
                    && line.contains("CPU 0/16")
            );
        }
    }

    #[test]
    fn monero_progress_fits_the_details_header() {
        assert!(monero_heading(None).contains("[#…/#…]"));
        let heading = monero_heading(Some((3123456, 3456789)));
        assert!(heading.contains("[#3123456/#3456789]"));
        assert!(heading.chars().count() <= 44);
    }

    #[test]
    fn grouped_rows_keep_selection_and_leave_single_accounts_plain() {
        use ratatui::{Terminal, backend::TestBackend};
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let chain = |slug: &str| {
            mnyawa_chains::NETWORKS
                .iter()
                .find(|n| n.slug == slug)
                .unwrap()
        };
        for slug in ["eth", "base"] {
            p.import(chain(slug), format!("0x{}", "12".repeat(20)))
                .unwrap();
        }
        p.import(chain("near"), "07".repeat(32)).unwrap();
        for theme in THEMES {
            for other in [
                theme.background,
                theme.panel,
                theme.group_header,
                theme.highlight,
            ] {
                assert_ne!(theme.group_row, other, "{}", theme.name);
            }
            let mut terminal = Terminal::new(TestBackend::new(80, 10)).unwrap();
            terminal
                .draw(|f| {
                    f.render_widget(Block::default().bg(theme.background), f.area());
                    portfolio(
                        f,
                        f.area(),
                        &p,
                        &[vec![0, 1], vec![2]],
                        &App::default(),
                        None,
                        theme,
                    );
                })
                .unwrap();
            let buffer = terminal.backend().buffer();
            for x in [0, 79] {
                assert_eq!(buffer[(x, 1)].bg, theme.group_header);
                assert_eq!(buffer[(x, 2)].bg, theme.highlight);
                assert_eq!(buffer[(x, 3)].bg, theme.group_row);
                assert_eq!(buffer[(x, 4)].bg, theme.background);
            }
        }
    }

    #[test]
    fn monero_balance_shows_scanning_only_while_active() {
        use ratatui::{Terminal, backend::TestBackend};
        let dir = tempfile::tempdir().unwrap();
        let p = monero_profile(dir.path());
        for width in [42, 44, 80, 120] {
            let mut terminal = Terminal::new(TestBackend::new(width, 4)).unwrap();
            for scanning in [Some(0), None] {
                terminal
                    .draw(|f| {
                        portfolio(
                            f,
                            f.area(),
                            &p,
                            &[vec![0]],
                            &App::default(),
                            scanning,
                            &THEMES[0],
                        )
                    })
                    .unwrap();
                let row: String = (0..width)
                    .map(|x| terminal.backend().buffer()[(x, 1)].symbol())
                    .collect();
                assert!(row.contains("Monero") && row.contains("XMR"));
                assert!(!row.contains("[#"));
                assert_eq!(row.contains("Scanning"), scanning.is_some());
                assert_eq!(row.contains("1.23"), scanning.is_none());
            }
        }
    }

    #[test]
    fn network_grid_shows_progress_and_all_states_at_minimum_size() {
        use ScanState::*;
        use ratatui::{Terminal, backend::TestBackend};
        let mut rows: Vec<_> = mnyawa_chains::NETWORKS
            .iter()
            .filter(|n| mnyawa_chains::recovery::supports_derivation(n))
            .map(|network| NetworkProgress {
                network,
                state: Queued,
                done: 0,
                total: 1,
            })
            .collect();
        for (row, state) in rows
            .iter_mut()
            .zip([Fetching, Funded, Partial, Empty, Failed])
        {
            row.state = state;
            row.done = usize::from(state != Fetching);
        }
        let render = |rows: &[NetworkProgress], tick| {
            let mut t = Terminal::new(TestBackend::new(46, 12)).unwrap();
            t.draw(|f| scan_grid(f, f.area(), &THEMES[0], rows, tick))
                .unwrap();
            t.backend()
                .buffer()
                .content
                .iter()
                .map(|c| c.symbol())
                .collect::<String>()
        };
        let active = render(&rows, 0);
        for label in [
            "4/30 networks",
            "13%",
            "4/30 checks",
            "2 funded",
            "2 with errors",
            "⠋ BTC",
            "✓ ETH",
            "! XBT",
            "○ SOL",
            "✗ ZEC",
            "· XLAYER",
            "━",
            "─",
        ] {
            assert!(active.contains(label), "missing {label}");
        }
        assert!(render(&rows, 1).contains("⠙ BTC"));
        for row in &mut rows {
            row.state = Empty;
            row.done = 1;
        }
        let complete = render(&rows, 2);
        assert!(complete.contains("Scan complete · 30/30 networks") && complete.contains("100%"));
        assert_eq!(complete.matches('○').count(), 30);
    }

    #[test]
    fn provider_colors_and_reading_marks_follow_the_latest_attempt() {
        for theme in THEMES {
            let active = provider_lines(
                "Balance",
                ("xmr-node.cakewallet.com:18081", None),
                LookupStatus::default(),
                true,
                42,
                theme,
            );
            assert_eq!(active[0].spans[1].style.fg, Some(theme.pending));
            assert_ne!(theme.pending, theme.muted);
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
                    false,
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
                let cell = reading("$12.50".into(), 9, status.success(), None, false, theme);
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
        for theme in THEMES {
            for width in [10, 28] {
                let text = reading(
                    "$48,380".into(),
                    width,
                    Some(true),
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
                assert_eq!(pct.fg, theme.selected_holdings.loss);
                assert_eq!(pct.bg, theme.highlight);
            }
        }
    }
}

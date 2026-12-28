use super::theme::{THEMES, Theme};
use super::{App, NAME_LIMIT, Profile, Screen, WATCH_ONLY, destinations};
use ratatui::{
    Frame,
    layout::{Constraint::*, Layout, Rect},
    style::Stylize,
    text::{Line, Text},
    widgets::{
        Block, Borders, Cell, List, ListState, Padding, Paragraph, Row, Table, TableState, Wrap,
    },
};

pub fn fits(w: u16, h: u16) -> bool {
    w >= 50 && h >= 21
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

fn portfolio(
    f: &mut Frame,
    area: Rect,
    p: &Profile,
    indices: &[usize],
    selected: usize,
    theme: &Theme,
) {
    let available = area.width;
    let network = (available - 41).clamp(7, 20);
    let numeric = available - network - 9;
    let balance = (numeric - 2) / 3;
    let price = balance;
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
        let amount = number(
            a.balance()
                .map_or_else(|| "-".into(), |(v, _)| crate::compact_balance(&v)),
            balance.into(),
        );
        let value = number(a.usd_balance().unwrap_or_else(|| "-".into()), usd.into());
        let quote = number(
            a.price()
                .map_or_else(|| "-".into(), |(v, _)| format!("${v}")),
            price.into(),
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
        Row::new(cells).height(height as u16)
    });
    let table = Table::new(rows, widths)
        .header(Row::new(header).fg(theme.muted).bold())
        .row_highlight_style(
            ratatui::style::Style::default()
                .bg(theme.highlight)
                .fg(theme.background)
                .bold(),
        );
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
                Paragraph::new("Resize to 50 × 21 or larger · Esc quit").wrap(Wrap { trim: true }),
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
        let [head, body, status, keys] = Layout::vertical([
            Length(header_height),
            Min(0),
            Length(status_height),
            Length(2),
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
        let hint = match self.screen {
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
                    Paragraph::new("Default group · Main\nImport watch-only address with i.")
                        .centered()
                        .fg(theme.muted),
                    detail,
                );
                "Enter Create   i Import   t Themes   q Quit"
            }
            Screen::Home => {
                let (members, pos, network) = self.selection(p);
                let (group, wallet) = self.location(p);
                let total = crate::portfolio_total(p);
                let inner_width = usize::from(body.width - 3);
                let mut summary = vec![Line::from(vec![
                    group.fg(theme.muted),
                    "  /  ".fg(theme.accent),
                    wallet.fg(theme.text).bold(),
                ])];
                if total.len() > inner_width
                    && let Some((amount, partial)) = total.split_once("  Partial")
                {
                    summary.push(Line::from(amount).fg(theme.highlight).bold());
                    summary.push(Line::from(format!("Partial{partial}")).fg(theme.muted));
                } else {
                    summary.push(Line::from(total.as_str()).fg(theme.highlight).bold());
                }
                let content_height = summary
                    .iter()
                    .map(|line| line.width().div_ceil(inner_width) as u16)
                    .sum::<u16>();
                let pad = u16::from(body.height >= content_height + 16);
                let panel = Block::default()
                    .bg(theme.panel)
                    .borders(Borders::LEFT)
                    .border_style(theme.accent)
                    .padding(Padding::new(1, 1, pad, pad));
                let [title, rows, info] =
                    Layout::vertical([Length(content_height + 2 * pad), Min(2), Length(7)])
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
                let a = &p.accounts()[self.account];
                let n = a.chain();
                let balance_age = a
                    .balance()
                    .map_or_else(|| "—".into(), |(_, t)| crate::age(t));
                let price_age = a.price().map_or_else(|| "—".into(), |(_, t)| crate::age(t));
                f.render_widget(
                    Paragraph::new(vec![
                        if members[pos].len() > 1 {
                            Line::from(format!(
                                "← →  {}/{}   {} · {}",
                                network + 1,
                                members[pos].len(),
                                n.name,
                                n.symbol
                            ))
                            .bold()
                        } else {
                            Line::from(format!("{} · {}", n.name, n.account_type())).bold()
                        },
                        Line::from(n.scope()).fg(theme.muted),
                        Line::raw(format!("Balance {balance_age} · Price {price_age}")),
                        Line::from(format!("Address → {}", n.balance_hosts())).fg(theme.muted),
                        Line::from(format!("{} price → {}", n.symbol, n.price_host()))
                            .fg(theme.muted),
                    ])
                    .wrap(Wrap { trim: false }),
                    info,
                );
                "g Groups e Edit group w Wallets n New t Theme\n↑↓  i Add  r Refresh  d Delete account  q Quit"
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
                "↑↓ Preview    Enter Save    Esc Cancel"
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
                "↑↓ Select    Enter Open    Esc Back"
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
                "Enter Save    Ctrl+U Clear    Esc Cancel"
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
                "Enter Continue    Ctrl+U Clear    Esc Back"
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
                "Enter Choose network    Esc Back"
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
                    Line::from(format!("Search   {}▏", &self.filter[start..])).fg(theme.highlight),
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
                "Type to filter    ↑↓  Select    Enter  Choose    Esc  Back"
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
                "Enter  Review    Ctrl+U  Clear    Esc  Back"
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
                "y Delete account    Esc / Enter Cancel"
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
                        Line::from(format!("{} price only", n.symbol)).fg(theme.muted),
                        Line::raw(n.price_host()),
                    ])
                    .wrap(Wrap { trim: false }),
                    body,
                );
                "y  Save & fetch    s  Save offline    Esc  Back"
            }
        };
        f.render_widget(
            Paragraph::new(self.message.as_str())
                .fg(theme.highlight)
                .wrap(Wrap { trim: true }),
            status,
        );
        f.render_widget(
            Paragraph::new(hint)
                .wrap(Wrap { trim: true })
                .fg(theme.muted),
            keys,
        );
    }
}

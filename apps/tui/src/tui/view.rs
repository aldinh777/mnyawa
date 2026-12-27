use super::{App, Profile, Screen};
use ratatui::{
    Frame,
    layout::{Constraint::*, Layout, Rect},
    style::{Color, Stylize},
    text::Line,
    widgets::{Block, List, ListState, Paragraph, Wrap},
};

const INK: Color = Color::Rgb(23, 22, 25);
const RICE: Color = Color::Rgb(255, 245, 230);
const EMBER: Color = Color::Rgb(255, 88, 45);
const MANGO: Color = Color::Rgb(255, 181, 41);
const MUTED: Color = Color::Rgb(189, 181, 174);

pub fn fits(w: u16, h: u16) -> bool {
    w >= 50 && h >= 21
}

fn list(f: &mut Frame, area: Rect, items: Vec<String>, index: usize) {
    let widget = List::new(items)
        .highlight_symbol(" › ")
        .highlight_style(ratatui::style::Style::default().bg(MANGO).fg(INK).bold());
    f.render_stateful_widget(
        widget,
        area,
        &mut ListState::default().with_selected(Some(index)),
    );
}
impl App {
    pub(super) fn draw(&self, f: &mut Frame, p: &Profile) {
        let area = f.area();
        f.render_widget(Block::new().bg(INK).fg(RICE), area);
        if !fits(area.width, area.height) {
            f.render_widget(
                Paragraph::new("Resize to 50 × 21 or larger · Esc quit").wrap(Wrap { trim: true }),
                area,
            );
            return;
        }
        let width = area.width.min(92);
        let pane = Rect::new((area.width - width) / 2 + 2, 1, width - 4, area.height - 2);
        let [head, body, status, keys] =
            Layout::vertical([Length(2), Min(0), Length(3), Length(2)]).areas(pane);
        f.render_widget(
            Line::from(vec![
                " Mnyala Wallet ".fg(INK).bg(EMBER).bold(),
                "   WATCH ONLY".fg(MUTED),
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
                    Line::from("Your keys. Your devices.").centered().fg(MUTED),
                    tag,
                );
                f.render_widget(
                    Line::from("  ›  Import watch-only address  ".bg(MANGO).fg(INK).bold())
                        .centered(),
                    action,
                );
                f.render_widget(Paragraph::new("Track a public address on this device.\nNo private keys or recovery words needed.").centered().fg(MUTED),detail);
                "Enter  Import     q  Quit"
            }
            Screen::Home => {
                let [title, rows, info] =
                    Layout::vertical([Length(2), Min(1), Length(8)]).areas(body);
                let all = p.accounts();
                f.render_widget(
                    Line::from(format!(
                        "Portfolio   {}/{}    ·    USD",
                        self.account + 1,
                        all.len()
                    ))
                    .bold(),
                    title,
                );
                let items = all
                    .iter()
                    .map(|a| {
                        let addr = a.address();
                        let label = if addr.len() > 12 {
                            format!("{}…{}", &addr[..6], &addr[addr.len() - 4..])
                        } else {
                            addr.to_string()
                        };
                        format!("{:<20} {:<5} {label}", a.chain().name, a.chain().symbol)
                    })
                    .collect();
                list(f, rows, items, self.account);
                let a = &all[self.account];
                let n = a.chain();
                let balance = a
                    .balance()
                    .map(|(v, t)| format!("{v} {} ({})", n.symbol, crate::age(t)))
                    .unwrap_or("Unavailable".into());
                let price = a
                    .price()
                    .map(|(v, t)| format!("${v} ({})", crate::age(t)))
                    .unwrap_or("Unavailable".into());
                let value = a
                    .value()
                    .map(|v| format!("${v}"))
                    .unwrap_or("Unavailable".into());
                f.render_widget(
                    Paragraph::new(vec![
                        Line::raw(""),
                        Line::from(n.scope()).fg(MUTED),
                        Line::raw(format!("Balance   {balance}")),
                        Line::raw(format!("Price     {price}")),
                        Line::from(format!("Value     {value}")).bold().fg(MANGO),
                    ])
                    .wrap(Wrap { trim: false }),
                    info,
                );
                "↑↓  Select    i  Import    r  Refresh    q  Quit"
            }
            Screen::Networks => {
                let results = self.results();
                let [title, search, rows, scope] =
                    Layout::vertical([Length(2), Length(2), Min(1), Length(2)]).areas(body);
                f.render_widget(
                    Line::from(format!(
                        "01   Choose network   ·   {} results",
                        results.len()
                    ))
                    .bold(),
                    title,
                );
                let start = self.filter.len().saturating_sub(search.width as usize - 11);
                f.render_widget(
                    Line::from(format!("Search   {}▏", &self.filter[start..])).fg(MANGO),
                    search,
                );
                let items = results
                    .iter()
                    .map(|n| {
                        format!(
                            "{:<20} {} {}",
                            n.name,
                            n.symbol,
                            if n.enabled() { "" } else { "· price only" }
                        )
                    })
                    .collect();
                list(f, rows, items, self.network);
                let text = results
                    .get(self.network)
                    .map_or("No match. Backspace to edit.", |n| n.scope());
                f.render_widget(
                    Paragraph::new(text).wrap(Wrap { trim: true }).fg(MUTED),
                    scope,
                );
                "Type to filter    ↑↓  Select    Enter  Choose    Esc  Back"
            }
            Screen::Price => {
                let n = self.selected();
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from(format!("{} · {} / USD", n.name, n.symbol)).bold(),
                        Line::raw(""),
                        Line::raw(n.scope()),
                        Line::raw("No wallet address or keys are requested."),
                        Line::raw(""),
                        Line::from("USD quote providers").fg(MUTED),
                        Line::raw(n.price_host()),
                    ])
                    .wrap(Wrap { trim: false }),
                    body,
                );
                "y  Fetch price    Esc  Back"
            }
            Screen::Address => {
                let n = self.selected();
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from(format!("02   {} · {}", n.name, n.symbol)).bold(),
                        Line::from(n.scope()).fg(MUTED),
                        Line::raw(""),
                        Line::raw("Public address"),
                        Line::from(format!("{}▏", self.address)).fg(MANGO),
                        Line::raw(""),
                        Line::from("Never paste private keys or recovery words.").fg(MUTED),
                    ])
                    .wrap(Wrap { trim: false }),
                    body,
                );
                "Enter  Review    Ctrl+U  Clear    Esc  Back"
            }
            Screen::Review | Screen::Refresh => {
                let import = self.screen == Screen::Review;
                let (n, address) = if import {
                    (self.selected(), self.address.as_str())
                } else {
                    let a = &p.accounts()[self.account];
                    (a.chain(), a.address())
                };
                let title = if import {
                    "03   Confirm import"
                } else {
                    "Confirm refresh"
                };
                f.render_widget(
                    Paragraph::new(vec![
                        Line::from(format!("{title} · {}", n.name)).bold(),
                        Line::from(address).fg(MANGO),
                        Line::raw(""),
                        Line::from("Public address sent to").fg(MUTED),
                        Line::raw(n.balance_hosts()),
                        Line::from(format!("{} price only", n.symbol)).fg(MUTED),
                        Line::raw(n.price_host()),
                    ])
                    .wrap(Wrap { trim: false }),
                    body,
                );
                if import {
                    "y  Save & fetch    s  Save offline    Esc  Back"
                } else {
                    "y  Fetch balance & price    Esc  Cancel"
                }
            }
        };
        f.render_widget(
            Paragraph::new(self.message.as_str())
                .fg(MANGO)
                .wrap(Wrap { trim: true }),
            status,
        );
        f.render_widget(
            Paragraph::new(hint).wrap(Wrap { trim: true }).fg(MUTED),
            keys,
        );
    }
}

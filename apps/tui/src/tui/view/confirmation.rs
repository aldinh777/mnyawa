use super::Theme;
use crate::tui::recovery::MoneroPlan;
use crate::{Account, tui::tokens::TokenForm};
use mnyawa_wallet::watch::tokens::Token;
use ratatui::{Frame, layout::Rect, style::Stylize, text::Line, widgets::Block};

fn grouped(mut amount: String) -> String {
    let end = amount.find('.').unwrap_or(amount.len());
    for pos in (1..end).rev().skip(2).step_by(3) {
        amount.insert(pos, ',');
    }
    amount
}

pub(super) fn token(
    f: &mut Frame,
    account: &Account,
    token: &Token,
    form: &TokenForm,
    message: &str,
    theme: &Theme,
) {
    let area = f.area();
    let width = usize::from((area.width - 4).min(64));
    let network = account.chain();
    let symbol = form.label.as_deref().unwrap_or(token.symbol());
    let kind = crate::tui::tokens::kind(network.slug);
    let warning = if network.slug == "sol" {
        "Verify the mint. Symbols can be copied."
    } else {
        "Verify the contract. Symbols can be copied."
    };
    let heading = heading("Review token", network.name, width, theme);
    let mut balance = vec![
        Line::from(vec![
            "Balance  ".fg(theme.muted),
            format!(
                " {} ",
                if symbol.is_empty() {
                    "Unknown symbol"
                } else {
                    symbol
                }
            )
            .bg(theme.highlight)
            .fg(theme.background)
            .bold(),
        ])
        .centered(),
    ];
    let amount = token.balance().map_or_else(
        || "Unavailable · refresh after saving".into(),
        |b| grouped(b.0),
    );
    for part in amount.as_bytes().chunks(width) {
        balance.push(
            Line::from(String::from_utf8_lossy(part).into_owned())
                .centered()
                .bold(),
        );
    }
    let price = token.price().map_or("—".into(), |v| v.0);
    let value = token.usd_balance().unwrap_or("—".into());
    let unit = Line::from(vec![
        "Unit price  ".fg(theme.muted),
        price.clone().fg(theme.text),
    ]);
    let total = Line::from(vec![
        "Value  ".fg(theme.muted),
        value.clone().fg(theme.highlight).bold(),
    ]);
    if unit.width() + total.width() + 2 <= width {
        balance.push(pair(unit, total, width));
    } else {
        for (label, number) in [("Unit price", price), ("Value", value)] {
            balance.push(Line::from(label).fg(theme.muted));
            for part in number.as_bytes().chunks(width) {
                balance.push(Line::from(String::from_utf8_lossy(part).into_owned()).bold());
            }
        }
    }
    let mut contract = vec![pair(
        Line::from(kind.fg(theme.accent).bold()),
        Line::from(format!("{} decimals", token.decimals()).fg(theme.muted)),
        width,
    )];
    for part in token.id().as_bytes().chunks(width) {
        contract.push(Line::from(String::from_utf8_lossy(part)).bold());
    }
    let mut owner = vec![Line::from("Your account").fg(theme.muted)];
    for part in account.address().as_bytes().chunks(width) {
        owner.push(Line::from(String::from_utf8_lossy(part)));
    }
    let mut confirm = vec![Line::from(warning).fg(theme.highlight)];
    if symbol.is_empty() {
        let input = &form.input[form.input.len().saturating_sub(17)..];
        confirm.push(Line::from(vec![
            "Local symbol (1–16)  ".fg(theme.muted),
            format!("{input}▏").bold(),
        ]));
    }
    let mut chars = message.chars().peekable();
    while chars.peek().is_some() {
        confirm.push(Line::from(chars.by_ref().take(width).collect::<String>()).fg(theme.danger));
    }
    let keys = Line::from(vec![
        if symbol.is_empty() {
            " [Enter] Review symbol "
        } else {
            " [y] Save token "
        }
        .bg(theme.highlight)
        .fg(theme.background)
        .bold(),
        "    [Esc] Cancel".fg(theme.muted),
    ])
    .centered();

    sections(
        f,
        width,
        [vec![heading], balance, contract, owner, confirm, vec![keys]],
        theme,
    );
}

fn pair(mut left: Line<'static>, right: Line<'static>, width: usize) -> Line<'static> {
    let gap = width.saturating_sub(left.width() + right.width());
    left.push_span(" ".repeat(gap));
    left.spans.extend(right.spans);
    left
}

fn heading(
    title: &'static str,
    context: &'static str,
    width: usize,
    theme: &Theme,
) -> Line<'static> {
    pair(
        Line::from(title.bold()),
        Line::from(context.fg(theme.highlight).bold()),
        width,
    )
}

pub(super) fn monero(f: &mut Frame, plan: MoneroPlan, theme: &Theme) {
    let width = usize::from((f.area().width - 4).min(64));
    let heading = heading("Monero scan", super::SEED_WALLET, width, theme);
    let (title, description, action) = match plan {
        MoneroPlan::Resume => (
            "Resume scan".into(),
            "Continue at the next unscanned block.",
            " [y] Resume ",
        ),
        MoneroPlan::Start(h) => (
            format!("Start at block {h}"),
            "Unlock to scan once.",
            " [y] Continue ",
        ),
        MoneroPlan::Restart(h) => (
            format!("Restart from block {h}"),
            "This replaces saved progress.",
            " [y] Restart ",
        ),
    };
    let mut choice = vec![
        Line::from(title).bold().centered(),
        Line::from(description)
            .fg(if matches!(plan, MoneroPlan::Restart(_)) {
                theme.danger
            } else {
                theme.text
            })
            .centered(),
    ];
    if !matches!(plan, MoneroPlan::Start(_)) {
        choice.push(
            Line::from(vec![
                "[r] ".fg(theme.highlight).bold(),
                if matches!(plan, MoneroPlan::Resume) {
                    "Restart from a different height"
                } else {
                    "Choose a different height"
                }
                .fg(theme.muted),
            ])
            .centered(),
        );
    }
    let node = vec![
        Line::from("Remote node").fg(theme.accent).bold(),
        Line::from(mnyawa_chains::monero::NODE).bold(),
        Line::from("The node sees your IP and block range.").fg(theme.muted),
    ];
    let storage = vec![
        Line::from("Local storage").fg(theme.accent).bold(),
        Line::from("Keys and address stay on this device."),
        Line::from(vec![
            "Address and balance saved in ".into(),
            "plaintext".fg(theme.highlight).bold(),
            ".".into(),
        ]),
        Line::from("Progress is encrypted. Scans are manual."),
    ];
    let scope = vec![
        Line::from("Primary address only").fg(theme.accent).bold(),
        Line::from("Includes locked funds. Excludes mempool."),
    ];
    let keys = Line::from(vec![
        action.bg(theme.highlight).fg(theme.background).bold(),
        "    [Esc] Cancel".fg(theme.muted),
    ])
    .centered();
    sections(
        f,
        width,
        [vec![heading], choice, node, storage, scope, vec![keys]],
        theme,
    );
}

fn sections(f: &mut Frame, width: usize, sections: [Vec<Line>; 6], theme: &Theme) {
    let area = f.area();
    let rows = sections.iter().map(Vec::len).sum::<usize>();
    let gaps = usize::from(area.height)
        .saturating_sub(rows)
        .min(sections.len() - 1);
    let x = (area.width - width as u16) / 2;
    let mut y = area.height.saturating_sub((rows + gaps) as u16) / 2;
    for (index, lines) in sections.into_iter().enumerate() {
        if index > 0 && index <= gaps {
            y += 1;
        }
        for line in lines {
            if index == 1 || index == 2 {
                f.render_widget(
                    Block::new().bg(theme.panel),
                    Rect::new(x - 1, y, width as u16 + 2, 1),
                );
            }
            f.render_widget(line, Rect::new(x, y, width as u16, 1));
            y += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Profile, tui::theme::THEMES};
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn token_confirmation_separates_addresses_and_preserves_precision() {
        let dir = tempfile::tempdir().unwrap();
        let owner = format!("0x{}", "ab".repeat(20));
        let id = format!("0x{}", "cd".repeat(20));
        let sol = "US517G5965aydkZ46HS38QLi7UQiSojurfbQfKCELFx";
        let mint = "JEKNVnkbo3jma5nREBBJCDoXFVeKkD56V3xKrvRmWxFG";
        let near_owner = "ab".repeat(32);
        let near_token = format!("{}.near", "z".repeat(59));
        let data = format!(
            r#"{{"version":15,"accounts":[
            {{"group":"Main","wallet":"Test","network":"bsc","address":"{owner}","tokens":[
                {{"id":"{id}","symbol":"PEPE","decimals":18,"balance":{{"value":"757445139670741054305175","time":1}},"price":{{"value":"3740000","time":1}}}}
            ]}},
            {{"group":"Main","wallet":"Test","network":"sol","address":"{sol}","tokens":[
                {{"id":"{mint}","symbol":"TEST","decimals":9,"balance":{{"value":"0","time":1}}}}
            ]}},
            {{"group":"Main","wallet":"Test","network":"near","address":"{near_owner}","tokens":[
                {{"id":"{near_token}","symbol":"DEMO","decimals":24,"balance":{{"value":"1","time":1}}}}
            ]}}
        ]}}"#
        );
        std::fs::write(dir.path().join("watch.json"), data).unwrap();
        let p = Profile::open(dir.path()).unwrap();
        for (w, h) in [(50, 21), (80, 24), (130, 40)] {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            let mut render = |index: usize, form: &TokenForm| {
                let a = &p.accounts()[index];
                terminal
                    .draw(|f| token(f, a, &a.tokens()[0], form, "", &THEMES[0]))
                    .unwrap();
                terminal
                    .backend()
                    .buffer()
                    .content
                    .chunks(w as usize)
                    .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            let text = render(0, &TokenForm::default());
            for label in [
                "Review token",
                "BNB Smart Chain",
                "PEPE",
                "757,445.139670741054305175",
                "$0.000004",
                "$2.83",
                "ERC-20 contract",
                "18 decimals",
                &id,
                "Your account",
                &owner,
                "Verify the contract",
                "[y] Save token",
                "[Esc] Cancel",
            ] {
                assert!(text.contains(label), "missing {label} at {w}");
            }
            let near = render(2, &TokenForm::default());
            assert!(near.contains("NEP-141 contract") && near.contains("[y] Save token"));
            let compact = near.split_whitespace().collect::<String>();
            assert!(compact.contains(&near_owner) && compact.contains(&near_token));
            let solana = render(1, &TokenForm::default());
            for label in [
                "Solana mint",
                mint,
                sol,
                "0.000000000",
                "Unit price  —",
                "Value  —",
                "Verify the mint",
            ] {
                assert!(solana.contains(label), "missing {label} at {w}");
            }
            let local = render(
                1,
                &TokenForm {
                    label: Some(String::new()),
                    input: "LOCAL".into(),
                    ..TokenForm::default()
                },
            );
            assert!(
                local.contains("Local symbol")
                    && local.contains("LOCAL")
                    && local.contains("[Enter] Review symbol")
            );
        }
    }
}

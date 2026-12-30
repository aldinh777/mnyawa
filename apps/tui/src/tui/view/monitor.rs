use super::*;
use mnyawa_chains::monero::Transfer;
use mnyawa_wallet::watch::vault::monero::Details;

pub(super) fn summary(d: &Details, width: usize) -> String {
    let speed = d.speed;
    let occupied = d.activity.occupied();
    let slots = d.activity.downloads.len();
    let workers = d.activity.scanning();
    let capacity = d.activity.workers.len();
    let base = format!("{speed:.1} blocks/s · Queue {occupied}/{slots} · CPU {workers}/{capacity}");
    for suffix in [" · [s] Details · [Esc] Pause", " · [s] Details", " [s]"] {
        if base.chars().count() + suffix.chars().count() <= width {
            return base + suffix;
        }
    }
    format!("{speed:.1} blocks/s Q {occupied}/{slots} CPU {workers}/{capacity} [s]")
}

fn eta(left: u64, speed: f64) -> String {
    if speed <= 0.0 {
        return "—".into();
    }
    let secs = (left as f64 / speed).ceil() as u64;
    match secs {
        0..60 => format!("{secs}s"),
        60..3600 => format!("{}m {}s", secs / 60, secs % 60),
        3600..86400 => format!("{}h {}m", secs / 3600, secs / 60 % 60),
        _ => format!("{}d {}h", secs / 86400, secs / 3600 % 24),
    }
}

pub(super) fn draw(f: &mut Frame, d: &Details, t: &Theme) {
    let area = f.area();
    let width = area.width.min(72);
    let height = area.height.min(25);
    let rect = Rect::new(
        (area.width - width) / 2,
        (area.height - height) / 2,
        width,
        height,
    );
    let frame = Block::bordered()
        .bg(t.panel)
        .border_style(t.accent)
        .title(" Monero Scan Monitor ".fg(t.highlight).bold())
        .title_bottom(" [Esc] Back   [p] Pause ".fg(t.highlight))
        .padding(Padding::horizontal(1));
    let a = &d.activity;
    let mut lines = Vec::new();
    let provider = if a.height == 0 {
        "Connecting"
    } else if a
        .downloads
        .iter()
        .flatten()
        .any(|d| matches!(d.status, Transfer::Failed))
    {
        "Request failed"
    } else {
        "Mainnet"
    };
    let color = match provider {
        "Connecting" => t.pending,
        "Mainnet" => t.success,
        _ => t.failure,
    };
    lines.push(Line::from(vec![
        "Cake Wallet  ".bold(),
        provider.fg(color),
        format!("   {:.1} blocks/s", d.speed).fg(t.pending),
    ]));
    if a.height == 0 {
        lines.push(
            Line::from(format!("Waiting for node tip · {:.1}s", d.elapsed))
                .fg(if d.elapsed > 15.0 { t.failure } else { t.muted }),
        );
        lines.push(Line::from("Remaining —   ETA —").fg(t.muted));
    } else {
        let left = a.height.saturating_sub(a.next);
        lines.push(Line::from(format!(
            "{}   {:.2}% of chain",
            monero_status(d.blocks),
            100.0 * a.next as f64 / a.height as f64
        )));
        lines.push(Line::from(format!(
            "{left} blocks left   ETA {}",
            eta(left, d.speed)
        )));
    }
    let heading = |name: &str| Line::from(format!("─ {name} ")).fg(t.highlight).bold();
    if height >= 24 {
        lines.push(Line::default())
    }
    let size = if a.batch_size == 0 {
        String::new()
    } else {
        format!(" · {} blk", a.batch_size)
    };
    lines.push(heading(&format!(
        "Downloading {}  Queue {}/{}{size}",
        a.downloading(),
        a.occupied(),
        a.downloads.len()
    )));
    for (i, download) in a.downloads.iter().enumerate() {
        let (text, color) = if let Some(d) = download {
            let (status, color) = match d.status {
                Transfer::Fetching(start) => {
                    let elapsed = start.elapsed().as_secs_f64();
                    if elapsed >= 15.0 {
                        (format!("Slow {elapsed:.1}s"), t.failure)
                    } else {
                        (format!("Downloading {elapsed:.1}s"), t.pending)
                    }
                }
                Transfer::Ready(_, time) => {
                    (format!("Ready {:.1}s", time.as_secs_f64()), t.success)
                }
                Transfer::Processing(_) => ("Processing".into(), t.pending),
                Transfer::Failed => ("Failed".into(), t.failure),
            };
            let kb = d.received / 1000;
            let size = match (d.status, d.total) {
                (Transfer::Fetching(_), Some(total)) => format!("{kb}/{} KB", total / 1000),
                _ => format!("{kb} KB"),
            };
            let range = format!("#{}–#{}", d.first, d.last);
            let full = format!("{range}  {status}  {size}");
            let text = if full.chars().count() + 9 <= usize::from(width) {
                full
            } else {
                let label = status.split_whitespace().next().unwrap_or_default();
                let short = if label == "Downloading" { "↓" } else { label };
                let compact = format!("{range} {short} {size}");
                if compact.chars().count() + 9 <= usize::from(width) {
                    compact
                } else {
                    format!("{range} {short} {kb} KB")
                }
            };
            (text, color)
        } else {
            ("Idle".into(), t.muted)
        };
        lines.push(Line::from(format!(" D{}  {text}", i + 1)).fg(color));
    }
    if height >= 24 {
        lines.push(Line::default())
    }
    lines.push(heading(&format!(
        "CPU workers  {}/{} · blocks/s",
        a.scanning(),
        a.workers.len()
    )));
    for (row, pair) in a.workers.chunks(2).enumerate() {
        let mut line = Line::default();
        for (column, worker) in pair.iter().enumerate() {
            let id = row * 2 + column + 1;
            let (status, color) = match worker.block {
                Some(n) => (format!("#{n}"), t.pending),
                None => ("Idle".into(), t.muted),
            };
            let speed = worker.completed as f64 / d.elapsed.max(0.001);
            line.push_span(format!(" W{id:<2} {status:<9} {speed:>6.1}  ").fg(color));
        }
        lines.push(line);
    }
    if height >= 24 {
        lines.push(Line::default())
    }
    if height >= 25 {
        lines.push(heading("Pipeline"))
    }
    lines.push(Line::from(vec![
        format!("Ready {}   ", a.queued()).fg(t.success),
        format!("Awaiting merge {}", a.merging).fg(Color::LightBlue),
    ]));
    let saved = d.saved.map_or_else(|| "—".into(), |n| format!("#{n}"));
    lines.push(Line::from(format!(
        "Last saved {saved}   Unsaved {}/256",
        d.unsaved
    )));
    f.render_widget(Paragraph::new(lines).fg(t.text).block(frame), rect);
}

#[cfg(test)]
mod tests {
    use super::*;
    use mnyawa_chains::monero::Download;
    use ratatui::{Terminal, backend::TestBackend};
    use std::time::{Duration, Instant};

    #[test]
    fn monero_monitor_shows_all_slots_and_checkpoint_at_minimum_size() {
        let mut d = Details {
            speed: 10.0,
            elapsed: 20.0,
            blocks: Some((3123456, 3124056)),
            unsaved: 200,
            saved: Some(3123256),
            ..Default::default()
        };
        let a = &mut d.activity;
        a.batch_size = 128;
        a.next = 3123457;
        a.height = 3124057;
        a.merging = 42;
        a.downloads[2] = Some(Download {
            received: 560_000,
            total: None,
            first: 3123457,
            last: 3123712,
            status: Transfer::Processing(32),
        });
        a.workers[15].block = Some(3123457);
        a.workers[15].completed = 50;
        a.downloads[0] = Some(Download {
            received: 4_321_000,
            total: Some(12_801_136),
            first: 3123713,
            last: 3123840,
            status: Transfer::Fetching(Instant::now() - Duration::from_secs(16)),
        });
        a.downloads[1] = Some(Download {
            received: 8_765_000,
            total: None,
            first: 3123841,
            last: 3123928,
            status: Transfer::Ready(88, Duration::from_secs(3)),
        });
        for (w, h) in [(50, 21), (80, 30)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| draw(f, &d, &THEMES[0])).unwrap();
            let text: String = term
                .backend()
                .buffer()
                .content
                .iter()
                .map(|c| c.symbol())
                .collect();
            for expected in [
                "[#3123456/#3124056]",
                "600 blocks left",
                "ETA 1m 0s",
                "Downloading 1  Queue 3/4 · 128 blk",
                "Processing",
                "D4  Idle",
                "#3123713–#3123840",
                "Slow",
                "4321/12801 KB",
                "8765 KB",
                "Ready 3.0s",
                "D2  #3123841–#3123928",
                "CPU workers  1/16 · blocks/s",
                "W1  Idle",
                "W16 #3123457     2.5",
                "Ready 120",
                "Awaiting merge 42",
                "Last saved #3123256",
                "Unsaved 200/256",
                "[Esc] Back   [p] Pause",
            ] {
                assert!(text.contains(expected), "Missing {expected}");
            }
        }
    }
}

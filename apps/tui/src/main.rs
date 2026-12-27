mod tui;
use mnyawa_chains::{NETWORKS, Network};
use mnyawa_wallet::watch::{Account, Profile};
use std::io::IsTerminal;
use std::{
    io::{self, Write},
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, &'static str>;

fn main() {
    if std::env::args_os().len() != 1 {
        eprintln!("Usage: mnyawa");
        std::process::exit(2)
    }
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
fn prompt(label: &str) -> Result<String> {
    print!("{label} ");
    io::stdout().flush().map_err(|_| "Output unavailable")?;
    let mut s = String::new();
    io::stdin()
        .read_line(&mut s)
        .map_err(|_| "Cannot read input")?;
    Ok(s.trim().to_string())
}
fn index(s: &str) -> Option<usize> {
    s.parse::<usize>().ok()?.checked_sub(1)
}
fn age(t: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    match now.checked_sub(t) {
        None => "clock mismatch".into(),
        Some(s @ 0..=59) => format!("{s}s ago"),
        Some(s @ 60..=3599) => format!("{}m ago", s / 60),
        Some(s @ 3600..=86399) => format!("{}h ago", s / 3600),
        Some(s) => format!("{}d ago", s / 86400),
    }
}
fn show(i: usize, a: &Account) {
    let n = a.chain();
    let addr = a.address();
    let masked = if addr.len() > 12 {
        format!("{}…{}", &addr[..6], &addr[addr.len() - 4..])
    } else {
        "••••".into()
    };
    println!("\n{}. {} · {} · {masked}", i + 1, n.name, n.scope());
    let balance = a
        .balance()
        .map(|(v, t)| format!("{v} {} ({})", n.symbol, age(t)))
        .unwrap_or("Unavailable".into());
    let price = a
        .price()
        .map(|(v, t)| format!("${v} ({})", age(t)))
        .unwrap_or("Unavailable".into());
    let value = a
        .value()
        .map(|v| format!("${v}"))
        .unwrap_or("Unavailable".into());
    println!("   Balance  {balance}\n   USD price  {price}    Value  {value}");
}
fn disclosure(n: &Network) {
    println!(
        "Address lookup via {}. Price via {} ({} only). No history scan.",
        n.balance_hosts(),
        n.price_host(),
        n.symbol
    );
}
fn price_only(n: &Network) -> String {
    match mnyawa_chains::Client::new().and_then(|c| c.price(n)) {
        Ok((quote, time)) => format!("{}  ${} USD · {}", n.symbol, quote.display(), age(time)),
        Err(e) => format!("{} price unavailable · {e}", n.symbol),
    }
}
fn import(p: &mut Profile) -> Result<Option<usize>> {
    println!("\nOnly enter a public address. Never enter recovery words or private keys.");
    for (i, n) in NETWORKS.iter().enumerate() {
        println!("{:2}. {} ({})  {}", i + 1, n.name, n.symbol, n.scope());
    }
    loop {
        let choice = prompt("Network number or name (Enter to cancel):")?;
        if choice.is_empty() {
            return Ok(None);
        }
        let Some(n) = index(&choice).and_then(|i| NETWORKS.get(i)).or_else(|| {
            NETWORKS.iter().find(|n| {
                n.slug.eq_ignore_ascii_case(&choice) || n.name.eq_ignore_ascii_case(&choice)
            })
        }) else {
            println!("Select one of the listed networks.");
            continue;
        };
        if !n.enabled() {
            println!("{} Quote via {}.", n.scope(), n.price_host());
            if prompt("Fetch USD price? [y/N]")?.eq_ignore_ascii_case("y") {
                println!("{}", price_only(n));
            }
            continue;
        }
        loop {
            let address = prompt("Public address (Enter to cancel):")?;
            if address.is_empty() {
                return Ok(None);
            }
            if !n.validate(&address) {
                println!("Invalid or unsupported {} address. {}", n.name, n.scope());
                continue;
            }
            println!("\n{} · {}\n{address}", n.name, n.scope());
            disclosure(n);
            let answer = prompt(
                "[y] Import and fetch balance + USD price   [s] Save offline   [Enter] Cancel",
            )?;
            let fetch = matches!(answer.to_lowercase().as_str(), "y" | "yes");
            if !fetch && !answer.eq_ignore_ascii_case("s") {
                return Ok(None);
            }
            return match p.import(n, address) {
                Ok(i) => {
                    println!("Watch-only account saved.");
                    Ok(fetch.then_some(i))
                }
                Err(e) => {
                    println!("{e}");
                    Ok(None)
                }
            };
        }
    }
}
fn run() -> Result<()> {
    let dir = std::env::var_os("MNYAWA_DATA_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| dirs::data_local_dir().map(|dir| dir.join("mnyawa")))
        .filter(|dir| dir.is_absolute())
        .ok_or("No absolute local data directory")?;
    let mut p = Profile::open(&dir)?;
    if io::stdin().is_terminal() && io::stdout().is_terminal() {
        return tui::run(p);
    }
    println!("Mnyala Wallet · Watch only");
    loop {
        let action = if p.accounts().is_empty() {
            println!("\nWelcome to Mnyala\n  1. Import watch-only address");
            match prompt("Select an option (Enter to quit):")?.as_str() {
                "1" => import(&mut p)?,
                "" | "q" => break,
                _ => continue,
            }
        } else {
            println!("\nPortfolio · Last saved snapshots · USD");
            for (i, a) in p.accounts().iter().enumerate() {
                show(i, a)
            }
            match prompt("\n[i] Import watch-only address   [r] Refresh   [Enter] Quit")?
                .to_lowercase()
                .as_str()
            {
                "i" => import(&mut p)?,
                "r" => {
                    let i = if p.accounts().len() == 1 {
                        0
                    } else {
                        let Some(i) = index(&prompt("Account number:")?) else {
                            continue;
                        };
                        i
                    };
                    let Some(a) = p.accounts().get(i) else {
                        continue;
                    };
                    disclosure(a.chain());
                    prompt("Fetch balance and USD price? [y/N]")?
                        .eq_ignore_ascii_case("y")
                        .then_some(i)
                }
                "" | "q" => break,
                _ => continue,
            }
        };
        if let Some(i) = action {
            println!("Fetching balance and USD price…");
            for e in p.refresh(i)? {
                println!("{e}")
            }
        }
    }
    Ok(())
}

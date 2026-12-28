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
fn masked_address(addr: &str) -> String {
    if addr.len() > 12 {
        format!("{}…{}", &addr[..6], &addr[addr.len() - 4..])
    } else {
        "••••".into()
    }
}
fn deletion_summary(p: &Profile, index: usize) -> Result<String> {
    let entries = p.account_entries(index)?;
    let a = &p.accounts()[index];
    let (group, wallet) = a.location();
    let networks = entries
        .iter()
        .map(|&i| p.accounts()[i].chain().name)
        .collect::<Vec<_>>()
        .join(", ");
    let last = if p.wallet_rows(a.location()).len() == 1 {
        "\nThis wallet will also disappear."
    } else {
        ""
    };
    Ok(format!(
        "{group}  /  {wallet}\n{}\n\n{networks}\n\nRemove this address and saved balances from this device for every network shown.{last}\nFunds stay on-chain.",
        masked_address(a.address())
    ))
}
fn compact_balance(units: &str) -> String {
    let Some((whole, fraction)) = units.split_once('.') else {
        return units.into();
    };
    let digits = fraction[..fraction.len().min(4)].trim_end_matches('0');
    if !digits.is_empty() {
        format!("{whole}.{digits}")
    } else if whole == "0" && fraction.bytes().any(|b| b != b'0') {
        "<0.0001".into()
    } else {
        whole.into()
    }
}
fn portfolio_total(p: &Profile) -> String {
    let (value, missing) = p.portfolio_usd();
    match value {
        Some(total) if missing > 0 => {
            format!("Total Portfolio  {total} USD  Partial, {missing} missing")
        }
        Some(total) => format!("Total Portfolio  {total} USD"),
        None => "Total Portfolio  Unavailable".into(),
    }
}
fn show(i: usize, a: &Account) {
    let n = a.chain();
    let (group, wallet) = a.location();
    println!("\n{group} / {wallet} · {}", n.account_type());
    println!("{}. {} · {}", i + 1, n.name, n.scope());
    let balance = a
        .balance()
        .map(|(v, t)| format!("{} {} ({})", compact_balance(&v), n.symbol, age(t)))
        .unwrap_or("Unavailable".into());
    let price = a
        .price()
        .map(|(v, t)| format!("${v} ({})", age(t)))
        .unwrap_or("Unavailable".into());
    let value = a.usd_balance().unwrap_or("Unavailable".into());
    println!("   Balance  {balance}\n   USD price  {price}    USD balance  {value}");
    disclosure(n);
}
fn disclosure(n: &Network) {
    println!(
        "Address lookup via {}. Price via {} ({} only). No history scan.",
        n.balance_hosts(),
        n.price_host(),
        n.symbol
    );
}
fn watch_networks() -> impl Iterator<Item = (usize, &'static Network)> {
    // Keep existing network numbers stable for piped input.
    NETWORKS.iter().enumerate().filter(|(_, n)| n.enabled())
}

fn import(p: &mut Profile) -> Result<Option<usize>> {
    println!(
        "\nMain / Watch Only · Only enter a public address. Never enter recovery words or private keys."
    );
    for (i, n) in watch_networks() {
        println!("{:2}. {} ({})  {}", i + 1, n.name, n.symbol, n.scope());
    }
    loop {
        let choice = prompt("Network number or name (Enter to cancel):")?;
        if choice.is_empty() {
            return Ok(None);
        }
        let Some((_, n)) = watch_networks().find(|(i, n)| {
            index(&choice) == Some(*i)
                || n.slug.eq_ignore_ascii_case(&choice)
                || n.name.eq_ignore_ascii_case(&choice)
        }) else {
            println!("Select one of the listed networks.");
            continue;
        };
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
            println!("\n{}", portfolio_total(&p));
            for (i, a) in p.accounts().iter().enumerate() {
                show(i, a)
            }
            match prompt(
                "\n[i] Import watch-only address   [r] Refresh   [d] Delete account   [Enter] Quit",
            )?
            .to_lowercase()
            .as_str()
            {
                "i" => import(&mut p)?,
                action @ ("r" | "d") => {
                    let i = if p.accounts().len() == 1 {
                        0
                    } else {
                        let Some(i) = index(&prompt("Account number:")?) else {
                            continue;
                        };
                        i
                    };
                    if i >= p.accounts().len() {
                        continue;
                    }
                    if action == "d" {
                        println!("{}", deletion_summary(&p, i)?);
                        if prompt("Delete account? [y/N]")?.eq_ignore_ascii_case("y") {
                            p.delete_account(i)?;
                            println!("Account deleted.");
                        }
                        continue;
                    }
                    Some(i)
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

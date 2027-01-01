use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Serialize, Deserialize)]
struct Group {
    name: String,
    wallets: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct WalletRef {
    group: String,
    wallet: String,
    id: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Menu {
    #[serde(default)]
    seeds: Vec<WalletRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    avatars: Vec<WalletRef>,
    groups: Vec<Group>,
    group: String,
    wallet: String,
}

fn unique<'a>(names: impl Iterator<Item = &'a String>) -> Result<()> {
    let mut seen = BTreeSet::new();
    for s in names {
        if !valid_name(s) || !seen.insert(s) {
            return Err("Invalid or duplicate name.");
        }
    }
    Ok(())
}

impl Menu {
    fn add(&mut self, group: &str, wallet: &str) {
        if !self.groups.iter().any(|g| g.name == group) {
            self.groups.push(Group {
                name: group.into(),
                wallets: vec![],
            });
        }
        let g = self.groups.iter_mut().find(|g| g.name == group).unwrap();
        if !wallet.is_empty() && !g.wallets.iter().any(|w| w == wallet) {
            g.wallets.push(wallet.into());
        }
    }
    fn validate_refs(&self, items: &[WalletRef], error: &'static str) -> Result<()> {
        let mut ids = BTreeSet::new();
        let mut locations = BTreeSet::new();
        for item in items {
            if item.id.len() != 32
                || !item
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                || !ids.insert(&item.id)
                || !locations.insert((&item.group, &item.wallet))
                || !self
                    .groups
                    .iter()
                    .any(|g| g.name == item.group && g.wallets.contains(&item.wallet))
            {
                return Err(error);
            }
        }
        Ok(())
    }
    fn validate(&self) -> Result<()> {
        unique(self.groups.iter().map(|g| &g.name))?;
        for g in &self.groups {
            unique(g.wallets.iter())?;
        }
        self.validate_refs(&self.seeds, "Invalid seed wallet reference.")?;
        self.validate_refs(&self.avatars, "Invalid wallet avatar reference.")?;
        match self.groups.iter().find(|g| g.name == self.group) {
            Some(g)
                if g.wallets.contains(&self.wallet)
                    || (g.wallets.is_empty() && self.wallet.is_empty()) =>
            {
                Ok(())
            }
            None if self.groups.is_empty() && self.group.is_empty() && self.wallet.is_empty() => {
                Ok(())
            }
            _ => Err("Unknown group or wallet."),
        }
    }
}

fn move_entry<T>(entries: &mut Vec<T>, from: usize, to: usize) -> Result<()> {
    if to >= entries.len() {
        return Err("Already last.");
    }
    let entry = entries.remove(from);
    entries.insert(to, entry);
    Ok(())
}

pub fn update(v: &Value, mut accounts: Vec<Value>) -> Result<Value> {
    let mut m: Menu = if v["menu"].is_null() {
        let mut m = Menu::default();
        for a in &accounts {
            let (g, w) = location(a)?;
            m.add(g, w);
            if m.group.is_empty() {
                m.group = g.into();
                m.wallet = w.into();
            }
        }
        m
    } else {
        serde_json::from_value(v["menu"].clone()).map_err(|_| "Invalid saved menu.")?
    };
    m.validate()?;
    for a in &accounts {
        let (g, w) = location(a)?;
        m.add(g, w);
    }
    let action = v["action"].as_str().unwrap_or("load");
    match action {
        "load" => {}
        "select" | "create" | "group" => {
            let g = name(&v["group"])?;
            let w = if action == "group" || (action == "select" && v["wallet"] == "") {
                ""
            } else {
                name(&v["wallet"])?
            };
            if action != "select" {
                if m.groups
                    .iter()
                    .any(|x| x.name == g && (w.is_empty() || x.wallets.iter().any(|s| s == w)))
                {
                    return Err("Name already exists.");
                }
                m.add(g, w);
                if action == "create"
                    && let Some(id) = v["seedId"].as_str()
                {
                    m.seeds.push(WalletRef {
                        group: g.into(),
                        wallet: w.into(),
                        id: id.into(),
                    });
                }
            }
            m.group = g.into();
            m.wallet = w.into();
        }
        "avatar" => {
            let group = name(&v["group"])?;
            let wallet = name(&v["wallet"])?;
            if !m
                .groups
                .iter()
                .any(|g| g.name == group && g.wallets.iter().any(|w| w == wallet))
            {
                return Err("Unknown wallet.");
            }
            m.avatars.retain(|a| a.group != group || a.wallet != wallet);
            match v.get("avatarId") {
                Some(Value::Null) => {}
                Some(Value::String(id)) => m.avatars.push(WalletRef {
                    group: group.into(),
                    wallet: wallet.into(),
                    id: id.clone(),
                }),
                _ => return Err("Invalid wallet avatar reference."),
            }
        }
        "rename" | "delete" | "up" | "down" | "move" => {
            let group = v["target"] == "group";
            // Editing a row must not select it or refresh its accounts.
            let (group_name, wallet_name) = match v.get("subject") {
                Some(row) if group => (name(&row["group"])?, ""),
                Some(row) => (name(&row["group"])?, name(&row["wallet"])?),
                None => (m.group.as_str(), m.wallet.as_str()),
            };
            let active = group_name == m.group && (group || wallet_name == m.wallet);
            let i = m
                .groups
                .iter()
                .position(|g| g.name == group_name)
                .ok_or("Unknown group.")?;
            let wallets = &mut m.groups[i].wallets;
            let j = if group {
                i
            } else {
                wallets
                    .iter()
                    .position(|w| w == wallet_name)
                    .ok_or("Unknown wallet.")?
            };
            match action {
                "rename" => {
                    let new = name(&v["name"])?;
                    for item in m.seeds.iter_mut().chain(&mut m.avatars) {
                        if item.group == group_name {
                            if group {
                                item.group = new.into();
                            } else if item.wallet == wallet_name {
                                item.wallet = new.into();
                            }
                        }
                    }
                    for a in &mut accounts {
                        if a["group"] == group_name && (group || a["wallet"] == wallet_name) {
                            a[if group { "group" } else { "wallet" }] = json!(new);
                        }
                    }
                    if group {
                        m.groups[i].name = new.into();
                        if active {
                            m.group = new.into();
                        }
                    } else {
                        wallets[j] = new.into();
                        if active {
                            m.wallet = new.into();
                        }
                    }
                }
                "delete" if group => {
                    if !wallets.is_empty() {
                        return Err("Remove all wallets first.");
                    }
                    m.groups.remove(i);
                    if active {
                        m.group = m.groups.first().map(|g| g.name.clone()).unwrap_or_default();
                        m.wallet = m
                            .groups
                            .first()
                            .and_then(|g| g.wallets.first())
                            .cloned()
                            .unwrap_or_default();
                    }
                }
                "delete" => {
                    if accounts
                        .iter()
                        .any(|a| a["group"] == group_name && a["wallet"] == wallet_name)
                    {
                        return Err("Remove all accounts first.");
                    }
                    if let Some(k) = m
                        .seeds
                        .iter()
                        .position(|s| s.group == group_name && s.wallet == wallet_name)
                    {
                        if v["removeSeed"] != m.seeds[k].id {
                            return Err("Unlock this seed wallet before deleting it.");
                        }
                        m.seeds.remove(k);
                    }
                    m.avatars
                        .retain(|a| a.group != group_name || a.wallet != wallet_name);
                    wallets.remove(j);
                    if active {
                        m.wallet = wallets.first().cloned().unwrap_or_default();
                    }
                }
                _ => {
                    let k = match action {
                        "up" => j.checked_sub(1).ok_or("Already first.")?,
                        "down" => j + 1,
                        _ => v["to"]
                            .as_u64()
                            .and_then(|n| usize::try_from(n).ok())
                            .ok_or("Invalid position.")?,
                    };
                    if group {
                        move_entry(&mut m.groups, j, k)?;
                    } else if action == "move" && v.get("destination").is_some() {
                        let destination = name(&v["destination"])?;
                        let source = wallets.remove(j);
                        let target = m
                            .groups
                            .iter_mut()
                            .find(|g| g.name == destination)
                            .ok_or("Unknown group.")?;
                        if k > target.wallets.len() {
                            return Err("Invalid position.");
                        }
                        if target.wallets.contains(&source) {
                            return Err(
                                "That group already has a wallet with this name. Rename one first.",
                            );
                        }
                        target.wallets.insert(k, source);
                        for item in m.seeds.iter_mut().chain(&mut m.avatars) {
                            if item.group == group_name && item.wallet == wallet_name {
                                item.group = destination.into();
                            }
                        }
                        for account in &mut accounts {
                            if account["group"] == group_name && account["wallet"] == wallet_name {
                                account["group"] = json!(destination);
                            }
                        }
                        // Follow the active wallet, or fill the active group's first empty slot.
                        if active || (m.group == destination && m.wallet.is_empty()) {
                            m.wallet = wallet_name.into();
                            m.group = destination.into();
                        }
                    } else {
                        move_entry(wallets, j, k)?;
                    }
                }
            }
        }
        _ => return Err("Unknown menu action."),
    }
    m.validate()?;
    let mut scans = BTreeSet::new();
    for account in accounts.iter().filter(|a| a["network"] == "xmr") {
        let seed = m
            .seeds
            .iter()
            .find(|s| account["group"] == s.group && account["wallet"] == s.wallet)
            .ok_or("Monero needs a saved seed wallet.")?;
        if account["scanId"] != seed.id || !scans.insert(&seed.id) {
            return Err("Invalid Monero wallet link.");
        }
    }
    Ok(json!({"menu":m,"accounts":accounts}))
}

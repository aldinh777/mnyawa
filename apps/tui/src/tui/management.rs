use super::{Action, App, Key, Profile, Recovery, Screen, Step};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Entry<'a> {
    NewGroup,
    Group(&'a str, usize),
    Wallet(&'a str, &'a str, Option<usize>),
    NewWallet(&'a str),
}

use Entry::*;

impl App {
    pub(super) fn tree<'a>(&self, p: &'a Profile) -> Vec<Entry<'a>> {
        let mut rows = vec![NewGroup];
        let mut by_group = std::collections::BTreeMap::new();
        for w in p.wallets() {
            by_group
                .entry(w.group)
                .or_insert_with(Vec::new)
                .push(Wallet(w.group, w.name, w.account));
        }
        for (group, _) in p.groups() {
            let wallets = by_group.remove(group).unwrap_or_default();
            rows.push(Group(group, wallets.len()));
            if !self.collapsed.contains(group) {
                rows.extend(wallets);
                rows.push(NewWallet(group));
            }
        }
        rows
    }

    pub(super) fn show_wallets(&mut self, p: &Profile, cursor: usize) {
        let collapsed = std::mem::take(&mut self.collapsed);
        self.home();
        self.collapsed = collapsed;
        self.screen = Screen::Wallets;
        self.cursor = cursor.min(self.tree(p).len() - 1);
    }

    fn focus_group(&mut self, p: &Profile, group: &str) {
        self.cursor = self
            .tree(p)
            .iter()
            .position(|row| matches!(row, Group(g, _) if *g == group))
            .unwrap_or(0);
    }

    pub(super) fn focus_wallet(&mut self, p: &Profile, group: &str, wallet: &str) {
        self.collapsed.remove(group);
        let rows = self.tree(p);
        self.cursor = rows
            .iter()
            .position(|row| matches!(row, Wallet(g, w, _) if (*g, *w) == (group, wallet)))
            .or_else(|| {
                rows.iter()
                    .position(|row| matches!(row, Group(g, _) if *g == group))
            })
            .unwrap_or(0);
    }

    pub(super) fn select_saved_wallet(&mut self, p: &Profile) {
        let (g, w) = (
            std::mem::take(&mut self.group),
            std::mem::take(&mut self.wallet),
        );
        self.show_wallets(p, 0);
        self.focus_wallet(p, &g, &w);
    }

    pub(super) fn save_group(&mut self, p: &mut Profile) {
        let result = if self.screen == Screen::AddGroup {
            p.add_group(&self.group)
        } else {
            let Group(old, _) = self.tree(p)[self.cursor] else {
                return;
            };
            let old = old.to_owned();
            p.rename_group(&old, &self.group).map(|()| {
                if self.collapsed.remove(&old) {
                    self.collapsed.insert(self.group.clone());
                }
            })
        };
        match result {
            Ok(()) => {
                let group = std::mem::take(&mut self.group);
                self.show_wallets(p, 0);
                self.focus_group(p, &group);
            }
            Err(e) => self.message = e.into(),
        }
    }

    pub(super) fn move_entry(&mut self, p: &mut Profile, down: bool) {
        self.message.clear();
        match self.tree(p)[self.cursor] {
            Group(group, _) => {
                let index = p.groups().iter().position(|g| g.0 == group).unwrap();
                let group = group.to_owned();
                match p.move_group(index, down) {
                    Ok(_) => self.focus_group(p, &group),
                    Err(e) => self.message = e.into(),
                }
            }
            Wallet(group, name, _) => {
                let (group, name) = (group.to_owned(), name.to_owned());
                match p.step_wallet(&group, &name, down) {
                    Ok(dest) => self.focus_wallet(p, &dest, &name),
                    Err(e) => self.message = e.into(),
                }
            }
            _ => {}
        }
    }

    pub(super) fn manage(&mut self, k: Key, p: &mut Profile) -> Action {
        let rows = self.tree(p);
        match (k, rows[self.cursor]) {
            (Key::Up, _) => self.cursor = self.cursor.saturating_sub(1),
            (Key::Down, _) => self.cursor = (self.cursor + 1).min(rows.len() - 1),
            (Key::Left, Wallet(g, ..) | NewWallet(g)) => self.focus_group(p, g),
            (Key::Right, Group(g, _)) => {
                self.collapsed.remove(g);
            }
            (Key::Left, Group(g, _)) => {
                self.collapsed.insert(g.into());
            }
            (Key::Enter, Group(g, _)) => {
                if !self.collapsed.remove(g) {
                    self.collapsed.insert(g.into());
                }
            }
            (Key::Enter | Key::Char('a'), NewGroup) => {
                self.group.clear();
                self.screen = Screen::AddGroup;
            }
            (Key::Enter, NewWallet(g))
            | (Key::Char('a'), Group(g, _) | Wallet(g, ..) | NewWallet(g)) => {
                self.start_wallet(g);
            }
            (Key::Enter, Wallet(_, _, Some(index))) => return self.open_wallet(p, index),
            (Key::Enter, Wallet(g, w, None)) => {
                self.wallet_return = Some(self.cursor);
                self.group = g.into();
                self.wallet = w.into();
                self.screen = Screen::Networks;
            }
            (Key::Char('x'), Wallet(g, w, _)) => {
                if p.is_seed_wallet((g, w)) {
                    self.group = g.into();
                    self.wallet = w.into();
                    self.recovery = Recovery::default();
                    self.recovery.step = Step::Export;
                    self.screen = Screen::Recovery;
                } else {
                    self.message = "Watch-only wallets have no seed phrase.".into();
                }
            }
            (Key::Char('e'), Group(g, _)) => {
                self.group = g.into();
                self.screen = Screen::RenameGroup;
            }
            (Key::Char('e'), Wallet(g, w, _)) => {
                self.group = g.into();
                self.wallet = w.into();
                self.screen = Screen::RenameWallet;
            }
            (Key::Char('d') | Key::Delete, Group(g, 0)) => {
                self.group = g.into();
                self.screen = Screen::DeleteGroup;
            }
            (Key::Char('d') | Key::Delete, Group(..)) => {
                self.message = "Only empty groups can be deleted.".into()
            }
            (Key::Char('d') | Key::Delete, Wallet(g, w, None)) => {
                self.group = g.into();
                self.wallet = w.into();
                self.screen = Screen::DeleteWallet;
            }
            (Key::Char('d') | Key::Delete, Wallet(..)) => {
                self.message = "Only empty wallets can be deleted.".into()
            }
            _ => {}
        }
        Action::Stay
    }
}

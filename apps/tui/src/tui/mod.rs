mod clipboard;
mod details;
mod live;
mod management;
use management::Entry;
mod recovery;
use recovery::{Recovery, Step};
use zeroize::Zeroizing;
mod theme;
mod tokens;
mod view;
use crate::{Network, Profile, Result, watch_networks};
use crossterm::{
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode as Key, KeyEventKind,
        KeyModifiers,
    },
    execute,
};
use mnyawa_wallet::watch::names::{NameLookup, NameReview};
use mnyawa_wallet::watch::{MAIN, NAME_LIMIT, WATCH_ONLY, valid_name};
use std::path::Path;
use std::{io, time::Duration};
use theme::THEMES;

#[derive(Default, PartialEq, Debug, Clone, Copy)]
enum Screen {
    #[default]
    Home,
    Search,
    Themes,
    Wallets,
    RenameWallet,
    DeleteWallet,
    RenameGroup,
    AddGroup,
    DeleteGroup,
    Wallet,
    Source,
    Recovery,
    Networks,
    Address,
    Review,
    Names,
    Token,
    RemoveToken,
    Stake,
    ReviewStake,
    Delete,
}

#[derive(Default)]
struct App {
    screen: Screen,
    hidden: bool,
    recovery: Recovery,
    details: Option<details::Details>,
    monitor_open: bool,
    monero: Option<mnyawa_wallet::watch::vault::monero::Job>,
    name_lookup: Option<NameLookup>,
    name_review: Option<NameReview>,
    derived: Option<mnyawa_wallet::watch::vault::Derived>,
    theme: usize,
    theme_offset: std::cell::Cell<usize>,
    account: usize,
    token: Option<usize>,
    form: tokens::TokenForm,
    cursor: usize,
    group: String,
    wallet: String,
    collapsed: std::collections::BTreeSet<String>,
    wallet_return: Option<usize>,
    creating: bool,
    network: usize,
    filter: String,
    address: String,
    message: String,
}
enum Action {
    Stay,
    Exit,
    FetchWallet(Vec<usize>),
    FetchNew(usize),
    FetchPrices,
    FetchNamePrice,
    FindNames,
    SaveTheme,
    CopyAddress,
    CopyToken(String),
    FetchSelected,
    CopySeed,
}

impl App {
    fn start_names(&mut self, p: &Profile) {
        self.screen = Screen::Names;
        self.cursor = 0;
        match NameLookup::start(&p.accounts()[self.account]) {
            Ok(job) => self.name_lookup = Some(job),
            Err(e) => self.message = e.into(),
        }
    }

    fn poll_names(&mut self, p: &Profile) {
        if let Some(result) = self.name_lookup.as_ref().and_then(|job| job.poll(p)) {
            self.name_lookup = None;
            match result {
                Ok(review) => self.name_review = Some(review),
                Err(_) => self.message = "Name lookup failed. Press y to retry.".into(),
            }
        }
    }

    fn seed_source(&self) -> bool {
        matches!(self.cursor, 0 | 1)
    }

    fn source_name(&self) -> &str {
        if !self.wallet.is_empty() {
            &self.wallet
        } else if self.seed_source() {
            "BIP39"
        } else {
            WATCH_ONLY
        }
    }
    fn location<'a>(&self, p: &'a Profile) -> (&'a str, &'a str) {
        if let Some(account) = p.accounts().get(self.account) {
            return account.location();
        }
        let groups = p.groups();
        let group = groups
            .iter()
            .find(|(name, _)| *name == MAIN)
            .or(groups.first())
            .map_or(MAIN, |(name, _)| *name);
        (group, WATCH_ONLY)
    }

    fn start_wallet(&mut self, group: &str) {
        self.wallet_return = (self.screen == Screen::Wallets).then_some(self.cursor);
        self.cursor = 0;
        self.creating = true;
        self.group = group.into();
        self.screen = Screen::Wallet;
    }

    fn selection(&self, p: &Profile) -> (Vec<Vec<usize>>, usize, usize) {
        let rows = p.wallet_rows(self.location(p));
        let row = rows.iter().position(|r| r.contains(&self.account)).unwrap();
        let network = rows[row].iter().position(|&i| i == self.account).unwrap();
        (rows, row, network)
    }

    fn results(&self, p: &Profile) -> Vec<&'static Network> {
        let query = self.filter.to_ascii_lowercase();
        let seed = p.is_seed_wallet((&self.group, &self.wallet));
        watch_networks()
            .chain(
                mnyawa_chains::NETWORKS
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| seed && n.slug == "xmr"),
            )
            .filter(|(i, n)| {
                (i + 1).to_string() == query
                    || [n.name, n.slug, n.symbol]
                        .iter()
                        .any(|s| s.to_ascii_lowercase().contains(&query))
            })
            .map(|(_, n)| n)
            .collect()
    }
    fn selected(&self, p: &Profile) -> &'static Network {
        self.results(p)[self.network]
    }
    fn opened(&mut self, p: &mut Profile, index: usize) {
        self.account = index;
        self.home();
        if !p.accounts().is_empty() && p.remember_wallet(index).is_err() {
            self.message = "Could not save the current wallet preference".into();
        }
    }

    fn open_wallet(&mut self, p: &mut Profile, index: usize) -> Action {
        let changed = p.accounts()[index].location() != self.location(p);
        let account = if changed {
            p.preferred_network(index)
        } else {
            self.account
        };
        self.opened(p, account);
        if changed {
            Action::FetchWallet(wallet_indices(self, p))
        } else {
            Action::Stay
        }
    }
    fn home(&mut self) {
        *self = Self {
            hidden: self.hidden,
            monero: self.monero.take(),
            account: self.account,
            theme: self.theme,
            ..Self::default()
        };
    }
    fn save_theme(&mut self, dir: &Path) {
        if theme::save(dir, self.cursor).is_err() {
            self.message =
                "Could not save theme. Check local storage or press Esc to cancel.".into();
            return;
        }
        self.theme = self.cursor;
        self.home();
    }
    fn input(&mut self, s: &str) {
        if self.screen == Screen::Recovery {
            if let Err(e) = self.recovery.input(s) {
                self.message = e.into()
            }
            return;
        }
        if !s.is_ascii() || s.bytes().any(|c| c.is_ascii_control()) {
            self.message = "Use a single line of text".into();
            return;
        }
        let naming = matches!(
            self.screen,
            Screen::Wallet | Screen::RenameWallet | Screen::AddGroup | Screen::RenameGroup
        );
        let target = match self.screen {
            Screen::AddGroup | Screen::RenameGroup => &mut self.group,
            Screen::Wallet | Screen::RenameWallet => &mut self.wallet,
            Screen::Search => {
                self.cursor = 0;
                &mut self.filter
            }
            Screen::Networks => {
                self.network = 0;
                &mut self.filter
            }
            Screen::Token
                if self.form.lookup.is_none()
                    && self.form.label.is_none()
                    && self
                        .form
                        .preview
                        .as_ref()
                        .is_none_or(|v| v.token().symbol().is_empty()) =>
            {
                &mut self.form.input
            }
            Screen::Address | Screen::Stake => &mut self.address,
            _ => return,
        };
        if target.len() + s.len() <= if naming { NAME_LIMIT } else { 128 } {
            target.push_str(s)
        } else {
            self.message = "Input too long".into()
        }
    }
    fn terminal_input(&mut self, event: Event) -> Option<crossterm::event::KeyEvent> {
        if self.recovery.expired() {
            self.cancel_sensitive();
            return None;
        }
        match event {
            Event::Paste(s) => {
                let s = Zeroizing::new(s);
                if self.screen == Screen::Recovery {
                    self.input(&s)
                } else {
                    self.input(s.trim())
                }
                None
            }
            Event::Key(k) if k.kind == KeyEventKind::Press => Some(k),
            _ => None,
        }
    }

    fn key_event(&mut self, k: Key, modifiers: KeyModifiers, p: &mut Profile) -> Action {
        if self.screen == Screen::Wallets
            && modifiers == KeyModifiers::SHIFT
            && matches!(k, Key::Up | Key::Down)
        {
            self.move_entry(p, k == Key::Down);
            return Action::Stay;
        }
        self.key(k, p)
    }
    fn key(&mut self, k: Key, p: &mut Profile) -> Action {
        self.message.clear();
        let count = p.accounts().len();
        if self.screen == Screen::Home
            && !self.monitor_open
            && let Some(details) = &mut self.details
        {
            if k == Key::Char('c') {
                return Action::CopyAddress;
            }
            let receiving = details.receiving;
            details.key(k);
            if receiving || details.receiving {
                return Action::Stay;
            }
            // Use the portfolio handlers for actions shared with the selected row.
            match k {
                Key::Esc | Key::Char('q') => {
                    self.details = None;
                    return Action::Stay;
                }
                Key::Char('r' | 'R') => return Action::FetchSelected,
                Key::Char('C') if let Some(i) = self.token => {
                    let token = &p.accounts()[self.account].tokens()[i];
                    if token.hyper_kind().is_none() {
                        return Action::CopyToken(token.id().to_owned());
                    }
                    return Action::Stay;
                }
                Key::Char('d') | Key::Delete
                    if self.monero.as_ref().and_then(|j| j.index(p)) == Some(self.account) =>
                {
                    self.message = "Pause the scan before removing this account".into();
                    return Action::Stay;
                }
                Key::Char('a' | 'd') | Key::Delete => {}
                Key::Char('n' | 's' | 'm') if self.token.is_none() => {}
                _ => return Action::Stay,
            }
        }
        if self.details.is_some()
            && self.screen != Screen::Home
            && (k == Key::Esc
                || matches!(self.screen, Screen::RemoveToken | Screen::Delete)
                    && matches!(k, Key::Char('n') | Key::Enter))
        {
            let details = self.details.take();
            let token = self.token;
            self.home();
            self.details = details;
            self.token = token;
            return Action::Stay;
        }
        if self.monitor_open {
            match k {
                Key::Esc | Key::Char('s') => self.monitor_open = false,
                Key::Char('p') => {
                    self.monitor_open = false;
                    self.pause_monero(p);
                }
                Key::Char('q') => return Action::Exit,
                _ => {}
            }
            return Action::Stay;
        }
        if k == Key::Esc {
            match self.screen {
                Screen::Home if self.monero.is_some() => self.pause_monero(p),
                Screen::Home => return Action::Exit,
                Screen::Search => {
                    self.filter.clear();
                    self.screen = Screen::Home;
                }
                Screen::RemoveToken => self.screen = Screen::Home,
                Screen::AddGroup
                | Screen::RenameGroup
                | Screen::DeleteGroup
                | Screen::RenameWallet
                | Screen::DeleteWallet => self.show_wallets(p, self.cursor),
                Screen::Wallet if self.wallet_return.is_some() => {
                    self.show_wallets(p, self.wallet_return.unwrap())
                }
                Screen::Networks if !self.creating && self.wallet_return.is_some() => {
                    self.show_wallets(p, self.wallet_return.unwrap())
                }
                Screen::Source => self.screen = Screen::Wallet,
                Screen::Networks if self.creating => self.screen = Screen::Source,
                Screen::Address => {
                    self.address.clear();
                    self.screen = Screen::Networks
                }
                Screen::Review if self.derived.is_some() => {
                    self.derived = None;
                    self.address.clear();
                    self.screen = Screen::Networks;
                }
                Screen::Recovery if self.recovery.exporting() => {
                    self.show_wallets(p, self.cursor);
                }
                Screen::Recovery
                    if matches!(self.recovery.step, Step::PickContract | Step::Derive) =>
                {
                    self.recovery = Recovery::default();
                    self.screen = Screen::Networks;
                }
                Screen::Review => self.screen = Screen::Address,
                _ => self.home(),
            }
            return Action::Stay;
        }
        match self.screen {
            Screen::Search => self.search_key(k, p),
            Screen::Home => match k {
                Key::Char('h') => self.hidden = !self.hidden,
                Key::Char('/') if count > 0 => {
                    self.cursor = 0;
                    self.filter.clear();
                    self.screen = Screen::Search;
                }
                Key::Char(' ') if count > 0 => match p.toggle_tokens(self.account) {
                    Ok(_) => self.token = None,
                    Err(e) => self.message = e.into(),
                },
                Key::Char('R') if count > 0 => return Action::FetchSelected,
                Key::Enter | Key::Delete | Key::Char('a' | 'd' | 'p' | 's' | 'n' | 'm' | 'c')
                    if self.hidden && count > 0 =>
                {
                    self.message = "Press h to show balances and addresses".into();
                }
                Key::Char('c') if self.token.is_some() => {
                    let token = &p.accounts()[self.account].tokens()[self.token.unwrap()];
                    if token.hyper_kind().is_none() {
                        return Action::CopyToken(token.id().to_owned());
                    }
                    self.message = "Automatic position has no contract".into();
                }
                Key::Char('q') => return Action::Exit,
                Key::Char('t') => {
                    self.cursor = self.theme;
                    self.theme_offset.set(0);
                    self.screen = Screen::Themes;
                }
                Key::Enter if count > 0 => {
                    self.details = Some(details::Details::new(&p.accounts()[self.account]));
                }
                Key::Enter if count == 0 && p.wallets().is_empty() => {
                    self.start_wallet(self.location(p).0)
                }
                Key::Char('w') | Key::Enter if count == 0 || k == Key::Char('w') => {
                    let (group, wallet) = self.location(p);
                    self.show_wallets(p, 0);
                    self.focus_wallet(p, group, wallet);
                }
                Key::Char('i' | '1') => {
                    let (group, wallet) = self.location(p);
                    self.group = group.into();
                    self.wallet = wallet.into();
                    self.screen = Screen::Networks;
                }
                Key::Up | Key::Down | Key::Left | Key::Right if count > 0 => {
                    self.move_row(k, p);
                }
                Key::Char('a')
                    if count > 0
                        && (self.token.is_none() || self.details.is_some())
                        && p.accounts()[self.account].chain().supports_tokens() =>
                {
                    self.screen = Screen::Token
                }
                Key::Char('d') | Key::Delete if self.token.is_some() => {
                    if p.accounts()[self.account].chain().slug == "hypercore" {
                        self.message = "Auto-tracked · clears when the balance reaches zero".into();
                    } else {
                        self.screen = Screen::RemoveToken
                    }
                }
                Key::Char('p') if self.token.is_some() => {}
                Key::Char('n') if count > 0 && p.accounts()[self.account].can_find_names() => {
                    self.screen = Screen::Names;
                }
                Key::Char('s')
                    if self.monero.as_ref().and_then(|j| j.index(p)) == Some(self.account) =>
                {
                    self.monitor_open = true;
                }
                Key::Char('s')
                    if count > 0
                        && self.token.is_none()
                        && p.accounts()[self.account].chain().stake_link().is_some() =>
                {
                    self.address.clear();
                    self.screen = Screen::Stake;
                }
                Key::Char('m') if count > 0 && p.accounts()[self.account].chain().slug == "xmr" => {
                    let (group, wallet) = self.location(p);
                    self.group = group.into();
                    self.wallet = wallet.into();
                    self.start_monero(p);
                }
                Key::Char('p') if count > 0 && p.accounts()[self.account].chain().slug == "xmr" => {
                    self.message = "Monero proofs unavailable".into()
                }
                Key::Char('p') if count > 0 => {
                    if p.accounts()[self.account]
                        .candidate()
                        .is_some_and(|c| c.contract().is_some())
                    {
                        self.message = "Contract ownership proofs unavailable".into();
                    } else if p.accounts()[self.account].candidate().is_some() {
                        self.screen = Screen::Recovery;
                        self.recovery.step = Step::Challenge;
                    } else {
                        self.message = "Watch only · no signing key".into()
                    }
                }
                Key::Char('d') | Key::Delete if count > 0 => self.screen = Screen::Delete,
                Key::Char('r') if count > 0 => {
                    return Action::FetchWallet(wallet_indices(self, p));
                }
                _ => {}
            },
            Screen::Themes => match k {
                Key::Up if self.cursor >= 2 => self.cursor -= 2,
                Key::Down if self.cursor + 2 < THEMES.len() => self.cursor += 2,
                Key::Left => self.cursor -= self.cursor % 2,
                Key::Right => self.cursor += 1 - self.cursor % 2,
                Key::Enter => return Action::SaveTheme,
                _ => {}
            },
            Screen::Wallets => return self.manage(k, p),
            Screen::RenameWallet => match k {
                Key::Backspace => {
                    self.wallet.pop();
                }
                Key::Char(c) => self.input(&c.to_string()),
                Key::Enter => {
                    let Entry::Wallet(_, old, _) = self.tree(p)[self.cursor] else {
                        return Action::Stay;
                    };
                    let old = old.to_owned();
                    match p.rename_wallet(&self.group, &old, &self.wallet) {
                        Ok(()) => self.select_saved_wallet(p),
                        Err(e) => self.message = e.into(),
                    }
                }
                _ => {}
            },
            Screen::DeleteWallet => match k {
                Key::Char('y') => match p.delete_wallet(&self.group, &self.wallet) {
                    Ok(()) => self.show_wallets(p, self.cursor),
                    Err(e) => self.message = e.into(),
                },
                Key::Enter | Key::Char('n') => self.show_wallets(p, self.cursor),
                _ => {}
            },
            Screen::DeleteGroup => match k {
                Key::Char('y') => match p.delete_group(&self.group) {
                    Ok(()) => {
                        self.collapsed.remove(&self.group);
                        self.show_wallets(p, self.cursor);
                    }
                    Err(e) => self.message = e.into(),
                },
                Key::Char('n') | Key::Enter => self.show_wallets(p, self.cursor),
                _ => {}
            },
            Screen::AddGroup | Screen::RenameGroup => match k {
                Key::Backspace => {
                    self.group.pop();
                }
                Key::Char(c) => self.input(&c.to_string()),
                Key::Enter => self.save_group(p),
                _ => {}
            },
            Screen::Wallet => match k {
                Key::Backspace => {
                    self.wallet.pop();
                }
                Key::Char(c) => self.input(&c.to_string()),
                Key::Enter if self.wallet.is_empty() || valid_name(&self.wallet) => {
                    self.screen = Screen::Source
                }
                Key::Enter => {
                    self.message =
                        "Use letters, numbers, spaces, dots, - or _. Remove spaces at the ends."
                            .into()
                }
                _ => {}
            },
            Screen::Source => match k {
                Key::Up => self.cursor = self.cursor.saturating_sub(1),
                Key::Down => self.cursor = (self.cursor + 1).min(3),
                Key::Enter => {
                    let name = self.source_name().to_owned();
                    if p.wallets()
                        .iter()
                        .any(|w| w.group == self.group && w.name == name)
                    {
                        self.message =
                            "Wallet already exists. Open it from Wallet Management.".into();
                    } else if self.cursor == 3 {
                        match p.add_wallet(&self.group, &name) {
                            Ok(()) => {
                                self.wallet = name;
                                self.select_saved_wallet(p);
                            }
                            Err(e) => self.message = e.into(),
                        }
                    } else {
                        self.wallet = name;
                        self.screen = if self.cursor == 0 {
                            self.recovery = Recovery::create(p);
                            Screen::Recovery
                        } else if self.cursor == 1 {
                            Screen::Recovery
                        } else {
                            Screen::Networks
                        };
                    }
                }
                _ => {}
            },
            Screen::Recovery => match self.recovery_key(k, p) {
                Ok(action) => return action,
                Err(e) => self.message = e.into(),
            },
            Screen::Networks => match k {
                Key::Up => self.network = self.network.saturating_sub(1),
                Key::Down if self.network + 1 < self.results(p).len() => self.network += 1,
                Key::Enter if self.network < self.results(p).len() => {
                    if p.is_seed_wallet((&self.group, &self.wallet)) {
                        if self.selected(p).slug == "xmr" {
                            self.start_monero(p);
                        } else if mnyawa_chains::recovery::supports_derivation(self.selected(p)) {
                            self.recovery = Recovery::default();
                            self.recovery.step = if mnyawa_chains::recovery::contracts(
                                self.selected(p),
                            )
                            .is_empty()
                            {
                                Step::Derive
                            } else {
                                Step::PickContract
                            };
                            self.screen = Screen::Recovery;
                        } else {
                            self.message =
                                "No BIP39 path for this network. Use a watch wallet.".into()
                        }
                    } else {
                        self.screen = Screen::Address
                    }
                }
                Key::Backspace => {
                    self.filter.pop();
                    self.network = 0
                }
                Key::Char(c) => self.input(&c.to_string()),
                _ => {}
            },
            Screen::Address => match k {
                Key::Enter => {
                    if self.selected(p).validate(&self.address) {
                        self.screen = Screen::Review
                    } else {
                        self.message = "Invalid or unsupported address for this network".into()
                    }
                }
                Key::Backspace => {
                    self.address.pop();
                }
                Key::Char(c) => self.input(&c.to_string()),
                _ => {}
            },
            Screen::Review => {
                if k == Key::Char('y') {
                    let result = if let Some(derived) = &self.derived {
                        p.save_derived(derived)
                    } else {
                        p.import_into(
                            self.selected(p),
                            self.address.clone(),
                            &self.group,
                            &self.wallet,
                        )
                    };
                    match result {
                        Ok(i) => {
                            self.opened(p, i);
                            if p.accounts()[i].can_find_names() {
                                self.screen = Screen::Names;
                            }
                            return Action::FetchNew(i);
                        }
                        Err(e) => self.message = e.into(),
                    }
                }
            }
            Screen::Names => {
                if let Some(review) = &mut self.name_review {
                    match k {
                        Key::Up => self.cursor = self.cursor.saturating_sub(1),
                        Key::Down if self.cursor + 1 < review.entries().len() => self.cursor += 1,
                        Key::Char('s') if !review.entries().is_empty() => {
                            let count = review.entries().len();
                            match p.save_names(review) {
                                Ok(first) => {
                                    self.account = first + self.cursor;
                                    self.home();
                                    self.message = format!("Saved {count} NEAR names");
                                    if p.accounts()[first].price().is_none() {
                                        return Action::FetchNamePrice;
                                    }
                                }
                                Err(e) => self.message = e.into(),
                            }
                        }
                        _ => {}
                    }
                } else if self.name_lookup.is_none() && k == Key::Char('y') {
                    return Action::FindNames;
                }
            }
            Screen::Stake => match k {
                Key::Char(c) => self.input(&c.to_string()),
                Key::Backspace => {
                    self.address.pop();
                }
                Key::Enter => {
                    let a = &p.accounts()[self.account];
                    if a.chain().valid_stake_id(&self.address)
                        || (self.address.is_empty() && !a.stake_id().is_empty())
                    {
                        self.screen = Screen::ReviewStake;
                    } else {
                        self.message = "Invalid public staking ID".into();
                    }
                }
                _ => {}
            },
            Screen::ReviewStake if k == Key::Char('y') => {
                match p.link_stake(self.account, &self.address) {
                    Ok(()) => {
                        let unlink = self.address.is_empty();
                        self.home();
                        if unlink {
                            self.message = "Staking link removed".into();
                        } else {
                            return Action::FetchNew(self.account);
                        }
                    }
                    Err(e) => self.message = e.into(),
                }
            }
            Screen::ReviewStake => {}
            Screen::Token => self.token_key(k, p),
            Screen::RemoveToken => match k {
                Key::Char('y') => match p.remove_token(self.account, self.token.unwrap()) {
                    Ok(()) => {
                        self.home();
                        self.message = "Token removed".into();
                    }
                    Err(e) => self.message = e.into(),
                },
                Key::Char('n') | Key::Enter => self.screen = Screen::Home,
                _ => {}
            },
            Screen::Delete => match k {
                Key::Char('n') | Key::Enter => self.home(),
                Key::Char('y') => {
                    let (group, wallet) = self.location(p);
                    let location = (group.to_owned(), wallet.to_owned());
                    let (_, row, _) = self.selection(p);
                    match p.delete_account(self.account) {
                        Ok(()) => {
                            let rows = p.wallet_rows((&location.0, &location.1));
                            self.account =
                                rows.get(row).or_else(|| rows.last()).map_or(0, |r| r[0]);
                            self.account = p.preferred_network(self.account);
                            self.home();
                            self.message = "Account deleted from this device".into();
                            if rows.is_empty() {
                                if !p.accounts().is_empty()
                                    && p.remember_wallet(self.account).is_err()
                                {
                                    self.message = "Could not save wallet preference".into();
                                }
                                return Action::FetchWallet(wallet_indices(self, p));
                            }
                        }
                        Err(e) => self.message = e.into(),
                    }
                }
                _ => {}
            },
        }
        Action::Stay
    }
}

pub(super) fn run(mut p: Profile, dir: &Path) -> Result<()> {
    let mut terminal = ratatui::try_init().map_err(|_| "Could not open terminal")?;
    let result = interactive(&mut terminal, &mut p, dir);
    let _ = execute!(io::stdout(), DisableBracketedPaste);
    ratatui::restore();
    result.map_err(|_| "Terminal I/O failed")
}

fn wallet_indices(app: &App, p: &Profile) -> Vec<usize> {
    p.wallet_rows(app.location(p))
        .into_iter()
        .flatten()
        .collect()
}

fn interactive(t: &mut ratatui::DefaultTerminal, p: &mut Profile, dir: &Path) -> io::Result<()> {
    execute!(io::stdout(), EnableBracketedPaste)?;
    let mut app = App {
        account: p.startup_account(),
        theme: theme::load(dir),
        ..App::default()
    };
    let mut live = live::Live::default();
    live.begin(p, wallet_indices(&app, p));
    loop {
        if app.recovery.expired() {
            app.cancel_sensitive()
        }
        app.recovery.poll();
        if let Some(i) = app.poll_monero(p) {
            live.add(p, i);
        }
        app.poll_names(p);
        app.form.poll(&mut app.message);
        live.poll(p, &mut app);
        t.draw(|f| app.draw(f, p))?;
        if !event::poll(Duration::from_millis(
            if live.busy()
                || app.form.lookup.is_some()
                || app.name_lookup.is_some()
                || app.monero.is_some()
                || app.recovery.step == Step::Scanning
            {
                100
            } else {
                1000
            },
        ))? {
            continue;
        }
        let Some(key) = app.terminal_input(event::read()?) else {
            continue;
        };
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                Key::Char('c') => break,
                Key::Char('u') => {
                    app.recovery.clear();
                    if matches!(app.screen, Screen::AddGroup | Screen::RenameGroup) {
                        app.group.clear();
                    }
                    if matches!(app.screen, Screen::Wallet | Screen::RenameWallet) {
                        app.wallet.clear();
                    }
                    if app.screen == Screen::Token {
                        app.form.input.clear();
                    }
                    if matches!(app.screen, Screen::Address | Screen::Stake) {
                        app.address.clear();
                    }
                    if app.screen == Screen::Search {
                        app.filter.clear();
                        app.cursor = 0;
                    }
                    if app.screen == Screen::Networks {
                        app.filter.clear();
                        app.network = 0
                    }
                }
                _ => {}
            }
            continue;
        }
        let size = t.size()?;
        if !view::fits(size.width, size.height) {
            if app.details.is_some() && matches!(key.code, Key::Esc | Key::Char('q')) {
                app.key(Key::Esc, p);
                continue;
            }
            if app.monitor_open && key.code == Key::Esc {
                app.monitor_open = false;
                continue;
            }
            if matches!(key.code, Key::Esc | Key::Char('q')) {
                break;
            }
            continue;
        }
        if live.busy()
            && !app.monitor_open
            && ((app.screen == Screen::Networks
                && key.code == Key::Enter
                && p.is_seed_wallet((&app.group, &app.wallet)))
                || (app.screen == Screen::Source && app.seed_source() && key.code == Key::Enter)
                || (app.screen == Screen::Home
                    && (matches!(key.code, Key::Char('m' | 'R'))
                        || (app.details.is_some() && key.code == Key::Char('r'))
                        || (app.details.is_none() && key.code == Key::Char('p')))))
        {
            app.message = "Wait for refresh to finish".into();
            continue;
        }
        match app.key_event(key.code, key.modifiers, p) {
            Action::Stay => {}
            Action::FetchNew(i) => {
                live.add(p, i);
                if app.screen == Screen::Names {
                    app.start_names(p);
                }
            }
            Action::FindNames => app.start_names(p),
            Action::FetchPrices => live.prices(p.price_targets(app.location(p))),
            Action::FetchNamePrice => {
                let account = &p.accounts()[app.account];
                if let Some(target) = p
                    .price_targets(account.location())
                    .into_iter()
                    .find(|t| t.matches(account))
                {
                    live.add_price(target);
                }
            }
            Action::Exit => break,
            Action::SaveTheme => app.save_theme(dir),
            Action::FetchSelected => live.selected(p, &app),
            Action::CopyToken(id) => {
                app.message = clipboard::copy_address(&id)
                    .map_or_else(Into::into, |_| "Token address copied".into());
            }
            Action::CopyAddress => {
                if let Some(view) = &mut app.details {
                    view.copy(clipboard::copy_address);
                }
            }
            Action::CopySeed => {
                if let Some(phrase) = &app.recovery.phrase {
                    app.message = match clipboard::copy(phrase) {
                        Ok(()) => "Copied. Clear your clipboard after use.",
                        Err(e) => e,
                    }
                    .into();
                }
            }
            Action::FetchWallet(indices) => live.begin(p, indices),
        }
    }
    if let Some(job) = app.monero.take() {
        job.pause(p).map_err(io::Error::other)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NETWORKS;
    use ratatui::{Terminal, backend::TestBackend};

    pub(super) fn render(app: &App, profile: &Profile, w: u16, h: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| app.draw(f, profile)).unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    #[test]
    fn staking_row_follows_network_and_link_requires_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let data=br#"{"version":14,"accounts":[{"group":"Main","wallet":"Test","network":"near","address":"test.near","balance":{"value":"520000000000000000000000","time":1},"stake":{"balance":{"value":"10250000000000000000000000","time":1}}}]}"#;
        std::fs::write(dir.path().join("watch.json"), data).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        for width in [50, 80, 120] {
            let screen = render(&app, &p, width, 24);
            let rows = screen
                .chars()
                .collect::<Vec<_>>()
                .chunks(width.into())
                .map(|v| v.iter().collect::<String>())
                .collect::<Vec<_>>();
            let i = rows.iter().position(|s| s.contains("~0.52")).unwrap();
            assert!(rows[i + 1].contains("└─ Staked") && rows[i + 1].contains("~10.25"));
            assert!(!rows[i + 1].contains(['✓', '✗']));
        }
        let n = NETWORKS.iter().find(|n| n.slug == "eth").unwrap();
        app.account = p
            .import_into(n, format!("0x{}", "ab".repeat(20)), "Main", "Test")
            .unwrap();
        let screen = render(&app, &p, 50, 21);
        assert!(screen.contains("[s] Stake link") && screen.contains("[a] Add Token"));
        app.key(Key::Char('s'), &mut p);
        app.input("123");
        app.key(Key::Enter, &mut p);
        assert!(render(&app, &p, 50, 21).contains("ethereum-beacon-api.publicnode.com"));
        assert!(p.accounts()[app.account].stake_id().is_empty());
        assert!(matches!(
            app.key(Key::Char('y'), &mut p),
            Action::FetchNew(_)
        ));
        assert_eq!(p.accounts()[app.account].stake_id(), "123");
        app.key(Key::Char('s'), &mut p);
        app.key(Key::Enter, &mut p);
        app.key(Key::Char('y'), &mut p);
        assert!(p.accounts()[app.account].stake_id().is_empty());
    }

    #[test]
    fn themes_preview_cancel_and_persist_without_changing_wallet_data() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        assert!(render(&app, &p, 50, 21).contains("[t] Themes"));
        app.key(Key::Char('t'), &mut p);
        for (i, theme) in THEMES.iter().enumerate() {
            if i % 2 == 1 {
                app.key(Key::Right, &mut p);
            } else if i > 0 {
                app.key(Key::Left, &mut p);
                app.key(Key::Down, &mut p);
            }
            let mut terminal = Terminal::new(TestBackend::new(50, 21)).unwrap();
            terminal.draw(|f| app.draw(f, &p)).unwrap();
            assert_eq!(terminal.backend().buffer()[(0, 0)].bg, theme.background);
            let header = &terminal.backend().buffer()[(3, 1)];
            assert_eq!(header.fg, theme.background);
            assert_eq!(header.bg, theme.accent);
            assert_eq!(app.cursor, i);
            let buffer = terminal.backend().buffer();
            let row = |label: &str| {
                buffer
                    .content
                    .chunks(50)
                    .find(|cells| {
                        cells
                            .iter()
                            .map(|c| c.symbol())
                            .collect::<String>()
                            .contains(label)
                    })
                    .unwrap()
            };
            let divider = row("Portfolio preview");
            assert_eq!(divider[3].symbol(), "─");
            assert_eq!(divider[3].fg, theme.accent);
            let summary = row("Total Portfolio");
            assert_eq!(summary[2].symbol(), "│");
            assert_eq!(summary[3].bg, theme.panel);
            let token = row("└─ Token");
            assert!(token[14].modifier.contains(ratatui::style::Modifier::BOLD));
            assert_eq!(token[14].fg, theme.holdings.token);
            assert_eq!(token[14].bg, theme.group_row);
            assert_eq!(token[44].fg, theme.holdings.loss);
            let stake = row("├─ Staked");
            assert!(
                stake[14..19]
                    .iter()
                    .chain(&stake[30..38])
                    .all(|cell| cell.symbol() == " ")
            );
            assert_eq!(stake[44].fg, theme.holdings.gain);
            assert_eq!(row("[EVM Accounts]")[2].bg, theme.group_header);
            let selected = row("• Ethereum");
            assert_eq!(selected[2].bg, theme.highlight);
            assert_eq!(selected[44].fg, theme.selected_holdings.gain);
            for (w, h) in [(50, 21), (80, 24), (100, 40)] {
                let screen = render(&app, &p, w, h);
                if h == 40 {
                    let rows = screen.chars().collect::<Vec<_>>();
                    let line = |y: usize| rows[y * 100..(y + 1) * 100].iter().collect::<String>();
                    assert!(line(19).trim().is_empty());
                    assert!(line(20).contains("Portfolio preview"));
                    assert!(line(33).contains("└─ Token"));
                    assert!(line(36).contains("Balance now"));
                }
                assert!(screen.contains(theme.description));
                assert!(
                    screen.contains(&format!("› {}", theme.name))
                        && screen.contains("[Enter] Save")
                );
                if h >= 24 {
                    assert!(screen.contains("Ethereum · EVM") && screen.contains("Balance now"));
                }
                let mut remaining = screen.as_str();
                for label in [
                    "Dark",
                    "Light",
                    theme.name,
                    "Portfolio preview",
                    "Total Portfolio",
                    "Hyperliquid",
                    "├─ Staked",
                    "├─ Spot",
                    "└─ Earn",
                    "[EVM Accounts]  2 networks",
                    "• Ethereum",
                    "• Base",
                    "└─ Token",
                ] {
                    remaining = remaining.split_once(label).unwrap().1;
                }
            }
        }
        app.key(Key::Esc, &mut p);
        assert_eq!(app.theme, 0);
        assert!(!dir.path().join("theme").exists());
        assert!(!dir.path().join("watch.json").exists());
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import(near, "sample-fixture.near".into()).unwrap();
        let path = dir.path().join("watch.json");
        let data = std::fs::read(&path).unwrap();
        assert!(render(&app, &p, 50, 21).contains("[t] Theme"));
        app.key(Key::Char('t'), &mut p);
        app.key(Key::Down, &mut p);
        assert!(matches!(app.key(Key::Enter, &mut p), Action::SaveTheme));
        app.save_theme(dir.path());
        assert_eq!(app.screen, Screen::Home);
        assert_eq!(THEMES[theme::load(dir.path())].name, "Monero");
        app.key(Key::Char('w'), &mut p);
        app.key(Key::Esc, &mut p);
        assert_eq!(app.theme, 2);
        assert_eq!(std::fs::read(path).unwrap(), data);
    }

    #[test]
    fn theme_list_keeps_a_neighbor_visible_in_both_directions() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Char('t'), &mut p);
        let count = theme::PAIRS.len();
        for (i, [dark, light]) in theme::PAIRS.iter().enumerate() {
            assert_eq!(dark.name, light.name);
            assert_eq!((dark.mode_name(), light.mode_name()), ("Dark", "Light"));
            let screen = render(&app, &p, 50, 21);
            let start = i.saturating_sub(2).min(count - 4);
            assert_eq!(app.theme_offset.get(), start);
            assert!(screen.contains(&format!("› {}", dark.name)));
            app.key(Key::Right, &mut p);
            let screen = render(&app, &p, 50, 21);
            assert_eq!(app.theme_offset.get(), start);
            assert!(screen.contains(&format!("› {}", light.name)));
            assert_eq!(app.cursor, 2 * i + 1);
            app.key(Key::Left, &mut p);
            assert_eq!(app.cursor, 2 * i);
            app.key(Key::Down, &mut p);
        }
        app.key(Key::Right, &mut p);
        assert_eq!(app.cursor, THEMES.len() - 1);
        for i in (0..count).rev() {
            render(&app, &p, 50, 21);
            assert_eq!(app.theme_offset.get(), i.saturating_sub(1).min(count - 4));
            assert_eq!(app.cursor, 2 * i + 1);
            app.key(Key::Up, &mut p);
        }
        assert_eq!(app.cursor, 1);
        app.save_theme(dir.path());
        assert_eq!(theme::load(dir.path()), 1);
    }

    #[test]
    fn legacy_theme_names_preserve_brightness() {
        let dir = tempfile::tempdir().unwrap();
        for (saved, name, mode) in [
            ("Ember", "Mnyala", "Dark"),
            ("Ember\nLight", "Mnyala", "Light"),
            ("OKX", "OKX Wallet", "Dark"),
            ("OKX\nLight", "OKX Wallet", "Light"),
            ("Phantom", "Phantom", "Dark"),
            ("Gem Wallet", "Gem Wallet", "Light"),
            ("near.com", "Near", "Dark"),
            ("NEAR Protocol", "Near", "Dark"),
            ("NEAR Protocol\nLight", "Near", "Light"),
        ] {
            std::fs::write(dir.path().join("theme"), saved).unwrap();
            let loaded = &THEMES[theme::load(dir.path())];
            assert_eq!((loaded.name, loaded.mode_name()), (name, mode));
        }
    }

    #[test]
    fn removed_themes_fall_back_to_mnyala() {
        let dir = tempfile::tempdir().unwrap();
        for saved in ["MEXC", "Coinbase\nLight", "Cake Wallet\nDark"] {
            std::fs::write(dir.path().join("theme"), saved).unwrap();
            let loaded = &THEMES[theme::load(dir.path())];
            assert_eq!((loaded.name, loaded.mode_name()), ("Mnyala", "Dark"));
        }
    }

    #[test]
    fn every_theme_round_trips_by_name() {
        let dir = tempfile::tempdir().unwrap();
        for index in 0..THEMES.len() {
            theme::save(dir.path(), index).unwrap();
            assert_eq!(theme::load(dir.path()), index);
        }
    }

    #[test]
    fn broken_theme_preference_and_failed_save_keep_the_default() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("theme"), "invalid").unwrap();
        assert_eq!(theme::load(dir.path()), 0);
        let mut app = App {
            screen: Screen::Themes,
            cursor: 1,
            ..App::default()
        };
        app.save_theme(&dir.path().join("missing"));
        assert_eq!(app.screen, Screen::Themes);
        assert_eq!(app.theme, 0);
        assert!(app.message.contains("Could not save"));
    }

    #[test]
    fn portfolio_panel_has_its_own_background_and_preserves_logo_colors() {
        use ratatui::style::Color;
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import(near, "sample-fixture.near".into()).unwrap();
        for (width, margin) in [(50, 2), (80, 2), (130, 4)] {
            let mut terminal = Terminal::new(TestBackend::new(width, 21)).unwrap();
            terminal.draw(|f| App::default().draw(f, &p)).unwrap();
            let logo = &terminal.backend().buffer()[(margin + 1, 1)];
            assert_eq!(logo.symbol(), "M");
            assert_eq!(logo.fg, Color::Rgb(0x16, 0x0e, 0x0b));
            assert_eq!(logo.bg, Color::Rgb(255, 120, 41));
            let buffer = terminal.backend().buffer();
            let key = buffer
                .content
                .windows(3)
                .position(|cells| cells.iter().map(|c| c.symbol()).eq(["[", "w", "]"]))
                .unwrap();
            for cell in &buffer.content[key..key + 3] {
                assert_eq!(cell.fg, THEMES[0].highlight);
            }
            assert_eq!(buffer.content[key + 4].fg, THEMES[0].text);
            let panel = buffer[(margin + 2, 2)].bg;
            assert_ne!(panel, buffer[(0, 2)].bg);
            assert_eq!(buffer[(margin + 2, 2)].symbol(), "M");
            assert_eq!(buffer[(margin + 2, 3)].symbol(), "T");
            assert_eq!(buffer[(margin + 2, 3)].bg, panel);
            assert_eq!(buffer[(width - margin - 1, 3)].bg, panel);
        }
    }

    #[test]
    fn portfolio_adds_space_around_sections_on_taller_terminals() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import(near, "sample-fixture.near".into()).unwrap();
        for (width, height) in [(80, 24), (120, 36)] {
            let screen = render(&App::default(), &p, width, height);
            let chars = screen.chars().collect::<Vec<_>>();
            let rows = chars
                .chunks(width as usize)
                .map(|line| line.iter().collect::<String>())
                .collect::<Vec<_>>();
            let row = |text: &str| rows.iter().position(|r| r.contains(text)).unwrap();
            assert_eq!(row("Network"), row("Total Portfolio") + 3);
            assert!(rows[row("Network") - 1].trim().is_empty());
            let top = row("┌");
            assert!(rows[top - 1].trim().is_empty());
            assert_eq!(row("Address"), top + if height >= 30 { 3 } else { 2 });
            assert!(rows.last().unwrap().trim().is_empty());
            assert!(screen.contains("[w] Wallets") && screen.contains("sample-fixture.near"));
        }
    }

    #[test]
    fn seed_contract_picker_precedes_unlock() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("watch.json"),br#"{"version":6,"seeds":[{"group":"Main","wallet":"Seed","salt":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}],"accounts":[{"group":"Main","wallet":"Seed","network":"near","address":"fixture.near"}]}"#).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let home = render(&App::default(), &p, 50, 21);
        assert!(home.contains("Seed Phrase Wallet") && home.contains("Account 1/1"));
        for (slug, names) in [
            ("ton", &["V4R1", "W5"][..]),
            ("strk", &["OpenZeppelin", "Argent", "Braavos"][..]),
        ] {
            let mut app = App::default();
            app.key(Key::Char('i'), &mut p);
            app.input(slug);
            app.key(Key::Enter, &mut p);
            assert!(app.recovery.step == Step::PickContract);
            let view = render(&app, &p, 50, 21);
            for name in names {
                assert!(view.contains(name));
                app.key(Key::Down, &mut p);
            }
            app.key(Key::Enter, &mut p);
            assert!(app.recovery.step == Step::Derive);
            assert!(render(&app, &p, 50, 21).contains(names.last().unwrap()));
            app.key(Key::Esc, &mut p);
            assert_eq!(app.screen, Screen::Networks);
            assert_eq!(p.accounts().len(), 1);
        }
    }

    #[test]
    fn monero_requires_height_confirmation_and_unlock() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("watch.json"),br#"{"version":6,"seeds":[{"group":"Main","wallet":"Seed","salt":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}],"accounts":[{"group":"Main","wallet":"Seed","network":"near","address":"fixture.near"}]}"#).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Char('i'), &mut p);
        app.input("xmr");
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == Step::MoneroHeight);
        app.key(Key::Enter, &mut p);
        assert!(!app.message.is_empty());
        app.input("0");
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == Step::MoneroConfirm);
        let text = render(&app, &p, 50, 21);
        assert!(text.contains("xmr-node.cakewallet.com") && text.contains("plaintext"));
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == Step::MoneroConfirm);
        app.key(Key::Char('y'), &mut p);
        app.input("synthetic");
        assert!(!render(&app, &p, 50, 21).contains("synthetic"));
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == Step::MoneroUnlock && !app.message.is_empty());
        app.cancel_sensitive();
        assert_eq!(app.screen, Screen::Home);
        assert_eq!(p.accounts().len(), 1);
    }

    #[test]
    fn seed_add_asks_for_local_unlock_and_fails_closed_without_vault() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("watch.json"),br#"{"version":6,"seeds":[{"group":"Main","wallet":"Seed","salt":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}],"accounts":[{"group":"Main","wallet":"Seed","network":"near","address":"fixture.near"}]}"#).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Char('i'), &mut p);
        app.input("eth");
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Recovery);
        app.input("synthetic");
        let screen = render(&app, &p, 80, 24);
        assert!(screen.contains("Vault password") && !screen.contains("synthetic"));
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Recovery);
        assert!(!app.message.is_empty() && app.address.is_empty());
        app.key(Key::Esc, &mut p);
        assert_eq!(app.screen, Screen::Networks);
        app.home();
        app.screen = Screen::Recovery;
        let words = Zeroizing::new(bip39::Mnemonic::from_entropy(&[0; 16]).unwrap().to_string());
        app.input(&words);
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == Step::UnlockImport);
        assert!(render(&app, &p, 80, 24).contains("Global vault password"));
        app.cancel_sensitive();
        assert_eq!(app.screen, Screen::Home);
        assert_eq!(p.accounts().len(), 1);
    }

    #[test]
    fn near_add_and_saved_implicit_address_disclose_name_lookup() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Char('i'), &mut p);
        app.input("near");
        app.key(Key::Enter, &mut p);
        app.input(&"07".repeat(32));
        app.key(Key::Enter, &mut p);
        let review = render(&app, &p, 50, 21);
        assert!(
            review.contains("Also check up to 8 names") && review.contains("free.rpc.fastnear.com")
        );
        assert!(matches!(
            app.key(Key::Char('y'), &mut p),
            Action::FetchNew(0)
        ));
        assert_eq!(app.screen, Screen::Names);
        app.key(Key::Esc, &mut p);
        assert_eq!(p.accounts().len(), 1);
        assert!(render(&app, &p, 50, 21).contains("[n] Names"));
        assert!(matches!(app.key(Key::Char('n'), &mut p), Action::Stay));
        let preview = render(&app, &p, 50, 21);
        assert!(preview.contains("api.fastnear.com") && preview.contains("free.rpc.fastnear.com"));
        assert!(app.name_lookup.is_none());
        assert!(matches!(app.key(Key::Char('y'), &mut p), Action::FindNames));
        app.key(Key::Esc, &mut p);
        assert_eq!(app.screen, Screen::Home);
    }

    #[test]
    fn keyboard_import_and_direct_refresh() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        assert!(render(&app, &p, 80, 24).contains("Import watch-only address"));
        for key in [Key::Enter, Key::Enter, Key::Down, Key::Down, Key::Enter] {
            app.key(key, &mut p);
        }
        app.input("near");
        app.key(Key::Enter, &mut p);
        app.input("invalid input");
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Address);
        assert!(render(&app, &p, 80, 24).contains("Invalid"));
        app.key(Key::Esc, &mut p);
        app.key(Key::Enter, &mut p);
        app.input("sample-fixture.near");
        app.key(Key::Enter, &mut p);
        let review = render(&app, &p, 50, 21);
        assert!(review.contains("coins.llama.fi") && review.contains("api.fastnear.com"));
        assert!(p.accounts().is_empty());
        assert!(matches!(
            app.key(Key::Char('y'), &mut p),
            Action::FetchNew(_)
        ));
        assert_eq!(p.accounts().len(), 1);
        let home = render(&app, &p, 80, 24);
        assert!(
            home.contains("Total Portfolio  Unavailable") && home.contains("sample-fixture.near")
        );
        for width in [50, 80, 130] {
            let screen = render(&app, &p, width, 21);
            assert!(screen.contains("[r] Refresh Wallet") && !screen.contains("Refresh Asset"));
            assert!(
                screen.contains("[free.rpc.fastnear.com]")
                    && screen.contains("[api.coingecko.com]")
            );
        }
        assert!(home.contains("api.fastnear.com") && home.contains("coins.llama.fi"));
        assert!(matches!(app.key(Key::Enter, &mut p), Action::Stay));
        assert!(render(&app, &p, 80, 24).contains("Asset details"));
        app.key(Key::Esc, &mut p);
        assert!(matches!(
            app.key(Key::Char('r'), &mut p),
            Action::FetchWallet(_)
        ));
        assert_eq!(app.screen, Screen::Home);
    }

    #[test]
    fn narrow_details_show_the_entire_address() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        let address = format!("{}.near", "a".repeat(59));
        p.import(near, address.clone()).unwrap();
        let screen = render(&App::default(), &p, 50, 21);
        let compact: String = screen.chars().filter(|c| !matches!(c, ' ' | '│')).collect();
        assert!(compact.contains(&format!("Address{address}")));
        assert!(screen.contains("api.coingecko.com") && screen.contains("[q] Quit"));
    }

    #[test]
    fn cache_marks_each_reading_and_the_portfolio() {
        let dir = tempfile::tempdir().unwrap();
        let saved = br#"{"version":7,"accounts":[{"group":"Main","wallet":"Example","network":"near","address":"fixture.near","balance":{"value":"2000000000000000000000000","time":10},"price":{"value":"2500000000000","time":20}}]}"#;
        std::fs::write(dir.path().join("watch.json"), saved).unwrap();
        let p = Profile::open(dir.path()).unwrap();
        for w in [50, 80, 130] {
            let screen = render(&App::default(), &p, w, 24);
            for label in ["~ cached", "~2", "~$2.50", "Total Portfolio  ~$5.00"] {
                assert!(screen.contains(label), "Missing {label} at {w}");
            }
        }
    }

    #[test]
    fn table_never_shows_legacy_snapshots_as_live() {
        let dir = tempfile::tempdir().unwrap();
        let old = br#"{"version":1,"accounts":[{"network":"near","address":"first-fixture.near","balance":{"value":"1250000000000000000000000","time":10},"price":{"value":"2500000000000","time":20}},{"network":"near","address":"second-fixture.near","balance":{"value":"0","time":10}},{"network":"near","address":"third-fixture.near","balance":{"value":"123456789012345678901234","time":10}}]}"#;
        std::fs::write(dir.path().join("watch.json"), old).unwrap();
        let p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        for width in [50, 80, 130] {
            let screen = render(&app, &p, width, 24);
            assert!(screen.contains("Total Portfolio  Unavailable") && !screen.contains("$3.13"));
            assert!(
                screen.contains("first-fixture.near")
                    && !screen.contains("second")
                    && !screen.contains("…near")
            );
            let chars = screen.chars().collect::<Vec<_>>();
            let lines = chars
                .chunks(width as usize)
                .map(|line| line.iter().collect::<String>())
                .collect::<Vec<_>>();
            assert!(lines[0].trim().is_empty());
            assert!(lines[1].contains("Mnyala Wallet"));
            let margin = if width == 130 { "    " } else { "  " };
            assert!(
                lines
                    .iter()
                    .any(|line| line.starts_with(&format!("{margin}Network"))
                        && line.contains("Price USD")
                        && line.ends_with(&format!("USD Balance{margin}")))
            );
            assert!(!screen.contains("1.25") && !screen.contains("$2.50"));
        }
        app.account = 2;
        let narrow = render(&app, &p, 50, 21);
        assert!(narrow.contains("third-fixture.near") && !narrow.contains("0.1234"));
    }

    #[test]
    fn balance_display_thresholds() {
        for (units, expected) in [
            ("0.000000", "0"),
            ("0.00009999", "<0.0001"),
            ("0.00010000", "0.0001"),
            ("123.456789", "123.4567"),
            ("100.000001", "100"),
            ("10", "10"),
        ] {
            assert_eq!(crate::compact_balance(units), expected);
        }
    }

    #[test]
    fn management_follows_active_wallet_into_collapsed_group_and_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import_into(near, "fixture.near".into(), "A", "Current")
            .unwrap();
        p.add_group("B").unwrap();
        let mut app = App::default();
        app.key(Key::Char('g'), &mut p);
        assert_eq!(app.screen, Screen::Home);
        app.key(Key::Char('w'), &mut p);
        for key in [Key::Down, Key::Down, Key::Left, Key::Up, Key::Up] {
            assert!(matches!(app.key(key, &mut p), Action::Stay));
        }
        assert!(app.collapsed.contains("B"));
        for (key, group) in [(Key::Down, "B"), (Key::Up, "A")] {
            assert!(matches!(
                app.key_event(key, KeyModifiers::SHIFT, &mut p),
                Action::Stay
            ));
            assert_eq!(app.location(&p), (group, "Current"));
            assert_eq!(
                app.tree(&p)[app.cursor],
                Entry::Wallet(group, "Current", Some(0))
            );
            assert!(app.collapsed.is_empty());
            for width in [50, 80, 120] {
                let screen = render(&app, &p, width, 21);
                assert!(screen.contains("Active") && screen.contains("Watch only"));
            }
        }
        for i in 0..20 {
            p.add_wallet("B", &format!("Item {i:02}")).unwrap();
        }
        for _ in 0..30 {
            app.key(Key::Down, &mut p);
        }
        assert_eq!(app.tree(&p)[app.cursor], Entry::NewWallet("B"));
        assert!(render(&app, &p, 50, 21).contains("Item 19"));
    }

    #[test]
    fn shift_arrows_move_groups_and_follow_the_highlight() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        for name in ["A", "B", "C"] {
            p.add_group(name).unwrap();
        }
        let mut app = App::default();
        app.key(Key::Char('w'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("[Shift+↑↓] Move"));
        for key in [Key::Up, Key::Down, Key::Down, Key::Down, Key::Up] {
            assert!(matches!(
                app.key_event(key, KeyModifiers::SHIFT, &mut p),
                Action::Stay
            ));
            assert_eq!(app.tree(&p)[app.cursor], Entry::Group("A", 0));
        }
        assert_eq!(app.cursor, 3);
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.groups(), [("B", None), ("A", None), ("C", None)]);
    }

    #[test]
    fn shift_moves_highlighted_wallet_and_startup_restores_open_wallet() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import_into(near, "first.near".into(), "Main", "Same")
            .unwrap();
        p.import_into(near, "second.near".into(), "Travel", "Same")
            .unwrap();
        p.add_wallet("Main", "Spare").unwrap();
        let mut app = App::default();
        app.key(Key::Char('w'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("[Shift+↑↓] Move"));
        for key in [Key::Up, Key::Down, Key::Down] {
            assert!(matches!(
                app.key_event(key, KeyModifiers::SHIFT, &mut p),
                Action::Stay
            ));
            assert_eq!(
                app.tree(&p)[app.cursor],
                Entry::Wallet("Main", "Same", Some(0))
            );
        }
        assert!(app.message.contains("already exists"));
        app.key(Key::Up, &mut p);
        for key in [Key::Down, Key::Down] {
            app.key_event(key, KeyModifiers::SHIFT, &mut p);
        }
        assert_eq!(
            app.tree(&p)[app.cursor],
            Entry::Wallet("Travel", "Spare", None)
        );
        app.key(Key::Down, &mut p);
        assert_eq!(app.account, 0);
        assert!(matches!(app.key(Key::Enter,&mut p),Action::FetchWallet(ids) if ids==[1]));
        app.key(Key::Char('w'), &mut p);
        app.key(Key::Up, &mut p);
        app.key(Key::Esc, &mut p);
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App {
            account: p.startup_account(),
            ..App::default()
        };
        assert_eq!(app.location(&p), ("Travel", "Same"));
        assert_eq!(wallet_indices(&app, &p), [1]);
        app.key(Key::Char('w'), &mut p);
        assert_eq!(
            app.tree(&p)[app.cursor],
            Entry::Wallet("Travel", "Same", Some(1))
        );
    }

    #[test]
    fn switch_refreshes_and_rename_stays_local() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        for (i, (group, wallet)) in [("Main", "First"), ("Main", "Other"), ("Travel", "First")]
            .into_iter()
            .enumerate()
        {
            p.import_into(near, format!("sample-{i}.near"), group, wallet)
                .unwrap();
        }
        let mut app = App::default();
        let home = render(&app, &p, 50, 21);
        assert!(home.contains("Watch Only Wallet") && home.contains("Account 1/1"));
        assert!(
            home.contains("[w] Wallets")
                && !home.contains("[g]")
                && !home.contains("[e]")
                && home.contains("[q] Quit")
        );
        app.key(Key::Char('e'), &mut p);
        assert_eq!(app.screen, Screen::Home);
        app.key(Key::Char('w'), &mut p);
        app.key(Key::Left, &mut p);
        let picker = render(&app, &p, 50, 21);
        assert_eq!(picker.matches("Main").count(), 1);
        for shortcut in ["[a] Add", "[e] Rename", "[d] Delete"] {
            assert!(picker.contains(shortcut));
        }
        app.key(Key::Char('d'), &mut p);
        assert_eq!(app.screen, Screen::Wallets);
        assert!(app.message.contains("Only empty"));
        app.key(Key::Enter, &mut p);
        assert!(!render(&app, &p, 50, 21).contains("Other"));
        app.key(Key::Down, &mut p);
        app.key(Key::Down, &mut p);
        assert!(matches!(app.key(Key::Enter, &mut p), Action::FetchWallet(ids) if ids == [2]));
        assert_eq!(app.location(&p), ("Travel", "First"));
        app.key(Key::Char('w'), &mut p);
        app.key(Key::Left, &mut p);
        app.key(Key::Char('e'), &mut p);
        app.input("s");
        app.key(Key::Esc, &mut p);
        assert_eq!(app.location(&p).0, "Travel");
        assert_eq!(app.screen, Screen::Wallets);
        for _ in 0..4 {
            app.key(Key::Up, &mut p);
        }
        app.key(Key::Char('e'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("Current group · Main"));
        assert!(render(&app, &p, 50, 21).contains("Main▏"));
        app.input("land");
        assert!(matches!(app.key(Key::Enter, &mut p), Action::Stay));
        assert_eq!(app.location(&p).0, "Travel");
        assert_eq!(app.screen, Screen::Wallets);
        app.key(Key::Down, &mut p);
        assert!(matches!(app.key(Key::Enter,&mut p),Action::FetchWallet(ids) if ids==[0]));
        assert_eq!(app.location(&p).0, "Mainland");
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.accounts()[1].location(), ("Mainland", "Other"));
        assert_eq!(p.accounts()[2].location(), ("Travel", "First"));
    }

    #[test]
    fn manage_groups_without_wallets() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        assert!(render(&app, &p, 50, 21).contains("[w] Wallets"));
        app.key(Key::Char('w'), &mut p);
        app.key(Key::Enter, &mut p);
        app.input("Work");
        app.key(Key::Enter, &mut p);
        assert!(render(&app, &p, 50, 21).contains("▾ Work"));
        app.key(Key::Char('e'), &mut p);
        app.input("s");
        app.key(Key::Enter, &mut p);
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Wallets);
        assert!(render(&app, &p, 50, 21).contains("▸ Works"));
        app.key(Key::Char('a'), &mut p);
        assert_eq!(app.screen, Screen::Wallet);
        assert_eq!(app.group, "Works");
        app.key(Key::Esc, &mut p);
        app.key(Key::Char('d'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("Delete empty group?"));
        app.key(Key::Enter, &mut p);
        assert_eq!(p.groups(), [("Works", None)]);
        app.key(Key::Delete, &mut p);
        app.key(Key::Char('y'), &mut p);
        assert!(p.groups().is_empty());
        assert!(render(&app, &p, 50, 21).contains("+ New group"));
    }

    #[test]
    fn wallets_menu_manages_selected_wallet_and_protects_accounts() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Char('w'), &mut p);
        let menu = render(&app, &p, 50, 21);
        assert!(menu.contains("Wallet Management") && menu.contains("+ New group"));
        app.key(Key::Enter, &mut p);
        app.input(MAIN);
        for key in [Key::Enter, Key::Down, Key::Enter] {
            app.key(key, &mut p);
        }
        assert_eq!(app.screen, Screen::Wallet);
        assert_eq!(app.group, MAIN);
        app.input("Spare");
        for key in [Key::Enter, Key::Down, Key::Down, Key::Down, Key::Enter] {
            assert!(matches!(app.key(key, &mut p), Action::Stay));
        }
        assert!(render(&app, &p, 50, 21).contains("Spare"));
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Networks);
        app.key(Key::Esc, &mut p);
        assert_eq!(app.screen, Screen::Wallets);
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import_into(near, "fixture.near".into(), MAIN, "First")
            .unwrap();
        app.key(Key::Char('d'), &mut p);
        assert!(app.message.contains("Only empty wallets"));
        app.key(Key::Down, &mut p);
        app.key(Key::Char('e'), &mut p);
        app.input("s");
        assert!(matches!(app.key(Key::Enter, &mut p), Action::Stay));
        assert_eq!(app.location(&p), (MAIN, "First"));
        assert_eq!(p.wallets()[1].name, "Spares");
        app.key(Key::Char('d'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("Delete empty wallet?"));
        app.key(Key::Enter, &mut p);
        assert_eq!(p.wallets().len(), 2);
        app.key(Key::Delete, &mut p);
        app.key(Key::Char('y'), &mut p);
        assert_eq!(p.wallets().len(), 1);
        app.key(Key::Up, &mut p);
        app.key(Key::Char('e'), &mut p);
        app.input("s");
        app.key(Key::Enter, &mut p);
        assert_eq!(app.location(&p), (MAIN, "Firsts"));
    }

    #[test]
    fn wallet_sources_follow_browser_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Enter, &mut p);
        app.key(Key::Enter, &mut p);
        let menu = render(&app, &p, 50, 21);
        let mut remaining = menu.as_str();
        for label in [
            "› Create Seed Phrase Wallet",
            "Import Seed Phrase Wallet",
            "Watch Only Wallet",
            "Empty watch wallet",
        ] {
            remaining = remaining
                .split_once(label)
                .expect("wallet source in order")
                .1;
        }
        app.key(Key::Down, &mut p);
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Recovery);
        assert!(app.recovery.step == Step::Words && !app.recovery.creating_seed);
        assert_eq!(app.wallet, "BIP39");
    }

    #[test]
    fn first_wallet_creates_main_only_on_save_or_uses_existing_group() {
        for existing in [None, Some("Savings")] {
            let dir = tempfile::tempdir().unwrap();
            let mut p = Profile::open(dir.path()).unwrap();
            if let Some(name) = existing {
                p.add_group(name).unwrap();
            }
            let mut app = App::default();
            app.key(Key::Enter, &mut p);
            assert_eq!(app.screen, Screen::Wallet);
            let expected = existing.unwrap_or(MAIN);
            assert_eq!(app.group, expected);
            assert!(!render(&app, &p, 50, 21).contains("Group name"));
            assert_eq!(p.groups().len(), usize::from(existing.is_some()));
            app.input("First");
            for key in [Key::Enter, Key::Down, Key::Down, Key::Down, Key::Enter] {
                app.key(key, &mut p);
            }
            drop(p);
            let p = Profile::open(dir.path()).unwrap();
            assert_eq!(p.groups(), [(expected, Some(0))]);
            assert_eq!(p.wallets()[0].name, "First");
        }
    }

    #[test]
    fn named_wallet_creation_switching_and_cancellation() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Enter, &mut p);
        app.input("bad/name");
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Wallet);
        app.key(Key::Esc, &mut p);
        assert!(!dir.path().join("watch.json").exists());
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import(near, "first-fixture.near".into()).unwrap();
        app.key(Key::Char('n'), &mut p);
        assert_eq!(app.screen, Screen::Home);
        assert!(!render(&app, &p, 50, 21).contains("[n]"));
        p.import_into(near, "other-fixture.near".into(), "Savings", "First")
            .unwrap();
        app.key(Key::Char('w'), &mut p);
        for _ in 0..3 {
            app.key(Key::Down, &mut p);
        }
        app.key(Key::Char('a'), &mut p);
        assert_eq!(app.screen, Screen::Wallet);
        assert!(render(&app, &p, 50, 21).contains("Group · Savings"));
        app.key(Key::Esc, &mut p);
        assert_eq!(app.screen, Screen::Wallets);
        assert_eq!(
            app.tree(&p)[app.cursor],
            Entry::Wallet("Savings", "First", Some(1))
        );
        app.key(Key::Char('a'), &mut p);
        app.input("Travel");
        app.key(Key::Enter, &mut p);
        assert!(render(&app, &p, 50, 21).contains("Seed Phrase Wallet"));
        app.key(Key::Down, &mut p);
        app.key(Key::Down, &mut p);
        app.key(Key::Enter, &mut p);
        app.input("near");
        app.key(Key::Enter, &mut p);
        app.input("second-fixture.near");
        app.key(Key::Enter, &mut p);
        assert!(render(&app, &p, 50, 21).contains("Savings  /  Travel"));
        assert!(matches!(
            app.key(Key::Char('y'), &mut p),
            Action::FetchNew(_)
        ));
        assert_eq!(p.accounts()[2].location(), ("Savings", "Travel"));
        app.key(Key::Char('i'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("Savings  /  Travel"));
        app.key(Key::Esc, &mut p);
        app.key(Key::Char('w'), &mut p);
        let picker = render(&app, &p, 50, 21);
        assert!(
            picker.contains("Watch Only") && picker.contains("Travel") && picker.contains("Active")
        );
        for _ in 0..4 {
            app.key(Key::Up, &mut p);
        }
        assert!(matches!(app.key(Key::Enter, &mut p), Action::FetchWallet(ids) if ids == [0]));
        assert_eq!(app.account, 0);
        assert!(render(&app, &p, 50, 21).contains("Account 1/1"));
    }

    #[test]
    fn evm_network_selection_and_wallet_refresh() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        for slug in ["eth", "near", "base"] {
            let n = NETWORKS.iter().find(|n| n.slug == slug).unwrap();
            let address = if slug == "near" {
                "short.near".into()
            } else {
                format!("0x{}", "ab".repeat(20))
            };
            p.import(n, address).unwrap();
        }
        let home = render(&app, &p, 50, 21);
        assert!(home.contains("Ethereum") && home.contains("Base") && home.contains("Account 1/2"));
        assert!(!home.contains("short.near"));
        app.key(Key::Right, &mut p);
        let selected = render(&app, &p, 50, 21);
        assert!(selected.contains("2/2   Base") && selected.contains("mainnet.base.org"));
        assert!(matches!(
            app.key(Key::Char('r'), &mut p),
            Action::FetchWallet(_)
        ));
        assert_eq!(app.account, 2);
        app.key(Key::Down, &mut p);
        assert_eq!(app.account, 1);
        app.key(Key::Up, &mut p);
        assert_eq!(app.account, 2);
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.preferred_network(0), 2);
    }

    #[test]
    fn near_group_remembers_the_address_and_deletes_only_that_entry() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import(near, "07".repeat(32)).unwrap();
        p.import_into(near, "outside.near".into(), MAIN, "Other")
            .unwrap();
        assert!(render(&app, &p, 130, 40).contains("Near Protocol"));
        assert!(!render(&app, &p, 80, 24).contains("[Near Accounts]"));
        p.import(near, "sample.near".into()).unwrap();
        for (width, height) in [(50, 21), (80, 24), (130, 40)] {
            let text = render(&app, &p, width, height);
            assert!(text.contains("[Near Accounts]  2 addresses"));
            assert!(!text.contains("[EVM Accounts]") && !text.contains("outside.near"));
        }
        assert_eq!(wallet_indices(&app, &p), [0, 2]);
        app.key(Key::Right, &mut p);
        let text = render(&app, &p, 80, 24);
        assert!(text.contains("sample.near") && text.contains("• sa…le"));
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.preferred_network(0), 2);
        app.key(Key::Char('d'), &mut p);
        let review = render(&app, &p, 80, 24);
        assert!(review.contains("Remove only this address") && !review.contains("empty wallet"));
        app.key(Key::Char('y'), &mut p);
        assert_eq!(p.accounts().len(), 2);
        assert!(p.accounts()[0].can_find_names());
        assert!(!render(&app, &p, 80, 24).contains("[Near Accounts]"));
    }

    #[test]
    fn single_evm_network_uses_a_plain_row_until_another_network_is_added() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let app = App::default();
        let address = format!("0x{}", "12".repeat(20));
        let chain = |slug: &str| NETWORKS.iter().find(|n| n.slug == slug).unwrap();
        p.import(chain("eth"), address.clone()).unwrap();
        for (w, h) in [(50, 21), (80, 24)] {
            let screen = render(&app, &p, w, h);
            assert!(screen.contains("Ethereum"));
            assert!(!screen.contains("[EVM Accounts]") && !screen.contains("• Ethereum"));
        }
        p.import(chain("base"), address).unwrap();
        let screen = render(&app, &p, 80, 24);
        assert!(screen.contains("[EVM Accounts]  2 networks"));
        assert!(screen.contains("• Ethereum") && screen.contains("• Base"));
    }

    #[test]
    fn evm_headings_and_selections_are_per_address() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        for id in ["12", "34"] {
            for slug in ["avax", "hyperevm", "pol", "mon"] {
                let n = NETWORKS.iter().find(|n| n.slug == slug).unwrap();
                p.import(n, format!("0x{}", id.repeat(20))).unwrap();
            }
        }
        let wide = render(&app, &p, 80, 40);
        assert_eq!(wide.matches("[EVM Accounts]").count(), 2);
        let mut lines = wide.split("[EVM Accounts]").skip(1);
        for _ in 0..2 {
            let group = lines.next().unwrap();
            for label in [
                "4 networks",
                "• Avalanche C-Chain",
                "• HyperEVM",
                "• Polygon PoS",
                "• Monad",
            ] {
                assert!(group.contains(label), "missing {label}");
            }
        }
        for key in [
            Key::Right,
            Key::Down,
            Key::Down,
            Key::Down,
            Key::Right,
            Key::Right,
            Key::Right,
        ] {
            app.key(key, &mut p);
        }
        assert_eq!(app.account, 7);
        app.key(Key::Up, &mut p);
        assert_eq!(app.account, 6);
        app.key(Key::Down, &mut p);
        assert_eq!(app.account, 7);
        let compact = render(&app, &p, 50, 21);
        assert!(compact.contains("[EVM Accounts]") && compact.contains("• Monad"));
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.preferred_network(0), 3);
        assert_eq!(p.preferred_network(4), 7);
    }

    #[test]
    fn wallet_refresh_includes_shared_networks_and_skips_other_wallets() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        assert!(matches!(app.key(Key::Char('R'), &mut p), Action::Stay));
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import_into(near, "other.near".into(), MAIN, "Other")
            .unwrap();
        for slug in ["eth", "base"] {
            let network = NETWORKS.iter().find(|n| n.slug == slug).unwrap();
            p.import(network, format!("0x{}", "ab".repeat(20))).unwrap();
        }
        p.import_into(near, "outside.near".into(), "Other", WATCH_ONLY)
            .unwrap();
        p.import(near, "inside.near".into()).unwrap();
        app.account = 2;
        let Action::FetchWallet(indices) = app.key(Key::Char('r'), &mut p) else {
            panic!("expected wallet refresh");
        };
        assert_eq!(app.account, 2);
        assert_eq!(indices, [1, 2, 4]);
        assert!(matches!(
            app.key(Key::Char('R'), &mut p),
            Action::FetchSelected
        ));
    }

    #[test]
    fn delete_requires_confirmation_and_returns_to_welcome() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        let address = format!("0x{}", "ab".repeat(20));
        for n in NETWORKS.iter().filter(|n| n.is_evm()) {
            p.import(n, address.clone()).unwrap();
        }
        assert!(render(&app, &p, 50, 21).contains("[d] Delete Account"));
        let before = std::fs::read(dir.path().join("watch.json")).unwrap();
        for cancel in [Key::Esc, Key::Enter, Key::Char('n')] {
            app.key(Key::Char('d'), &mut p);
            let screen = render(&app, &p, 50, 21);
            assert!(
                screen.contains("Ethereum")
                    && screen.contains("Base")
                    && screen.contains("X Layer")
            );
            assert!(screen.contains("Funds stay on-chain.") && !screen.contains(&address));
            app.key(cancel, &mut p);
            assert_eq!(app.screen, Screen::Home);
            assert_eq!(
                std::fs::read(dir.path().join("watch.json")).unwrap(),
                before
            );
        }
        app.key(Key::Delete, &mut p);
        assert!(
            matches!(app.key(Key::Char('y'), &mut p), Action::FetchWallet(ids) if ids.is_empty())
        );
        assert!(render(&app, &p, 50, 21).contains("Open Wallets"));
        drop(p);
        assert!(Profile::open(dir.path()).unwrap().accounts().is_empty());
    }

    #[test]
    fn scrolling_filtering_and_resize() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Char('i'), &mut p);
        app.key(Key::Down, &mut p);
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Address);
        assert_eq!(app.selected(&p).slug, "eth");
        assert!(p.accounts().is_empty());
        app.key(Key::Esc, &mut p);
        assert_eq!(app.screen, Screen::Networks);
        for query in ["monero", "xmr"] {
            app.input(query);
            assert!(app.results(&p).is_empty());
            app.key(Key::Enter, &mut p);
            assert_eq!(app.screen, Screen::Networks);
            app.filter.clear();
        }
        for _ in 0..32 {
            app.key(Key::Down, &mut p);
        }
        assert!(render(&app, &p, 50, 21).contains("X Layer"));
        app.input("no such network");
        app.key(Key::Enter, &mut p);
        assert!(render(&app, &p, 80, 24).contains("No match"));
        assert!(render(&app, &p, 24, 5).contains("Resize"));
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn masked_grid_advances_and_erases_across_words() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App {
            screen: Screen::Recovery,
            ..App::default()
        };
        assert!(super::tests::render(&app, &p, 50, 21).contains(" 1 ▏"));
        for c in "  example  ".chars() {
            app.key(Key::Char(c), &mut p);
        }
        let narrow = super::tests::render(&app, &p, 50, 21);
        assert!(!narrow.contains("example"));
        assert!(narrow.contains(" 1 ••••") && narrow.contains(" 2 ▏"));
        assert!(narrow.contains("[Space] Next word"));
        app.key(Key::Backspace, &mut p);
        assert_eq!(app.recovery.word_grid().active, 0);
        app.key(Key::Backspace, &mut p);
        assert_eq!(app.recovery.word_grid().typed, 6);
        app.recovery.clear();
        app.input("example\n\t   sample ");
        assert_eq!(app.recovery.word_grid().active, 2);
        app.recovery.clear();
        let words = Zeroizing::new(bip39::Mnemonic::from_entropy(&[0; 32]).unwrap().to_string());
        app.input(&words);
        for (w, h) in [(50, 21), (80, 24), (130, 40)] {
            let grid = super::tests::render(&app, &p, w, h);
            assert!(grid.contains(" 24 •") && grid.contains("24 words"));
            assert!(words.split_whitespace().all(|word| !grid.contains(word)));
        }
        app.input(" extra");
        assert_eq!(app.recovery.word_grid().filled, 0);
        assert!(app.message.contains("at most 24"));
        app.input(&words);
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == Step::Password);
        assert_eq!(app.recovery.word_grid().filled, 0);
    }

    #[test]
    fn invalid_words_stay_masked_and_red_until_corrected() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App {
            screen: Screen::Recovery,
            ..App::default()
        };
        app.key(Key::Char('a'), &mut p);
        assert!(!app.recovery.word_grid().invalid[0]);
        app.key(Key::Char(' '), &mut p);
        assert!(app.recovery.word_grid().invalid[0]);
        app.key(Key::Backspace, &mut p);
        assert!(!app.recovery.word_grid().invalid[0]);
        app.recovery.clear();
        app.input("example zzzz a");
        assert_eq!(
            &app.recovery.word_grid().invalid[..4],
            &[false, true, true, false]
        );
        let mut terminal = Terminal::new(TestBackend::new(50, 21)).unwrap();
        for (i, theme) in THEMES.iter().enumerate() {
            app.theme = i;
            terminal.draw(|f| app.draw(f, &p)).unwrap();
            let buffer = terminal.backend().buffer();
            assert_ne!(buffer[(2, 7)].bg, theme.danger);
            assert_eq!(buffer[(17, 7)].bg, theme.danger);
            assert_eq!(buffer[(32, 7)].bg, theme.danger);
            assert_eq!(buffer[(17, 7)].symbol(), "!");
            let text = buffer
                .content
                .iter()
                .map(|c| c.symbol())
                .collect::<String>();
            assert!(!text.contains("zzzz") && !text.contains("example"));
        }
        app.recovery.clear();
        for c in "examplez".chars() {
            app.key(Key::Char(c), &mut p);
        }
        assert!(app.recovery.word_grid().invalid[0]);
        app.key(Key::Backspace, &mut p);
        assert!(!app.recovery.word_grid().invalid[0]);
    }

    #[test]
    fn hidden_import_is_local_until_confirmed() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        for key in [Key::Enter, Key::Enter, Key::Down, Key::Enter] {
            assert!(matches!(app.key(key, &mut p), Action::Stay));
        }
        assert_eq!(app.screen, Screen::Recovery);
        let mut terminal = Terminal::new(TestBackend::new(50, 21)).unwrap();
        let mut draw = |app: &App, p: &Profile| {
            terminal.draw(|f| app.draw(f, p)).unwrap();
            terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect::<String>()
        };
        app.input("zzzz");
        app.key(Key::Enter, &mut p);
        assert!(app.message.contains("marked words"));
        assert!(app.recovery.word_grid().invalid[0]);
        app.recovery.clear();
        app.key(Key::Enter, &mut p);
        assert!(app.message.contains("checksum"));
        let words = Zeroizing::new(bip39::Mnemonic::from_entropy(&[0; 20]).unwrap().to_string());
        app.input(&words);
        let screen = draw(&app, &p);
        assert!(screen.contains("15 words"));
        assert!(!screen.contains(words.split_whitespace().next().unwrap()));
        app.key(Key::Enter, &mut p);
        let password = Zeroizing::new("x".repeat(15));
        app.input(&password);
        assert!(!draw(&app, &p).contains(&*password));
        app.key(Key::Enter, &mut p);
        assert!(draw(&app, &p).contains("Confirm your vault password"));
        app.input("different");
        app.key(Key::Enter, &mut p);
        assert!(app.message.contains("differ"));
        for _ in 0..2 {
            app.input(&password);
            app.key(Key::Enter, &mut p);
        }
        app.recovery.poll();
        assert!(app.recovery.step == Step::Preview);
        {
            let preview = app.recovery.preview();
            assert!(preview[0].address.starts_with("bc1q"));
            assert_eq!(preview[0].path, "m/84'/0'/0'/0/0");
            assert_eq!(preview[1].path, "m/44'/60'/0'/0/0");
            assert_eq!(preview[2].path, "m/44'/501'/0'/0'");
            for (w, h) in [(50, 21), (80, 24), (130, 40)] {
                let text = super::tests::render(&app, &p, w, h);
                for label in [
                    "Bitcoin · SegWit",
                    "Ethereum",
                    "Solana",
                    "51 checks · 30 networks",
                    "Index 0",
                    "[Tab]",
                    "Providers can link",
                    "api.fastnear.com",
                    "Scan all networks",
                ] {
                    assert!(text.contains(label), "Missing {label} at {w} columns");
                }
                for c in preview {
                    assert!(text.contains(&c.address) && text.contains(&c.path));
                }
            }
        }
        app.key(Key::Tab, &mut p);
        let details = draw(&app, &p);
        assert!(details.contains("Check 1 / 51"));
        assert!(details.contains("Funded   coins.llama.fi → api.kraken.com"));
        assert!(details.contains("mempool.cakewallet.com") && details.contains("mempool.emzy.de"));
        app.key(Key::End, &mut p);
        assert!(draw(&app, &p).contains("Check 51 / 51"));
        app.key(Key::Tab, &mut p);
        assert!(app.recovery.step == Step::Preview);
        assert!(!draw(&app, &p).contains("[←→]"));
        app.recovery.poll();
        assert!(app.recovery.step == Step::Preview);
        // Render the prepared targets without starting network workers.
        app.recovery.step = Step::Scanning;
        for (w, h) in [(50, 21), (80, 24), (130, 40)] {
            let screen = super::tests::render(&app, &p, w, h);
            for label in [
                "0/30 networks",
                "0/51 checks",
                "Queued",
                "Fetching",
                "No balance",
                "Funded + errors",
                "[Esc] Cancel",
            ] {
                assert!(screen.contains(label), "Missing {label} at {w}");
            }
            assert!(!screen.contains(&app.recovery.preview()[0].address));
        }
        app.recovery.step = Step::Overview;
        assert!(draw(&app, &p).contains("[s] Fetches USD prices"));
        assert!(matches!(app.key(Key::Char('s'), &mut p), Action::Stay));
        assert!(app.message.contains("Nothing saved"));
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == Step::Results);
        app.key(Key::Tab, &mut p);
        assert!(app.recovery.step == Step::Overview);
        assert!(matches!(app.key(Key::Char('e'), &mut p), Action::Stay));
        assert_eq!(app.screen, Screen::Wallets);
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert!(p.accounts().is_empty());
        assert!(p.is_seed_wallet((MAIN, "BIP39")));
    }
}

use super::{Action, App, Key, Profile, Result, Screen};
use bip39::Language;
use mnyawa_chains::recovery::{Candidate, Proof, entropy};
use mnyawa_wallet::watch::vault::{Import, NewSeed, Scan};
use std::time::{Duration, Instant};
use zeroize::{Zeroize, Zeroizing};

#[derive(Default, PartialEq, Eq)]
pub(super) enum Step {
    #[default]
    Words,
    Password,
    UnlockImport,
    Repeat,
    Preview,
    Details,
    Scanning,
    Overview,
    Results,
    Challenge,
    PickContract,
    Derive,
    MoneroHeight,
    MoneroConfirm,
    MoneroUnlock,
    Export,
    Backup,
    Revealed,
    ConfirmCopy,
    VerifyBackup,
    Authorize,
    Proof,
}
use Step::*;

pub(super) const WORD_SLOTS: usize = 24;

pub(super) struct WordGrid {
    pub filled: usize,
    pub active: usize,
    pub typed: usize,
    pub invalid: [bool; WORD_SLOTS],
}

#[derive(Default)]
pub(super) struct Recovery {
    pub step: Step,
    input: Zeroizing<String>,
    editing_word: bool,
    password: Zeroizing<String>,
    entropy: Zeroizing<Vec<u8>>,
    import: Option<Import>,
    pub creating_seed: bool,
    new_seed: Option<NewSeed>,
    scan: Option<Scan>,
    resume: bool,
    restore: Option<u64>,
    pub tick: usize,
    pub cursor: usize,
    challenge: String,
    proof: Option<Proof>,
    pub phrase: Option<bip39::Mnemonic>,
    last_input: Option<Instant>,
}

pub(super) enum MoneroPlan {
    Resume,
    Start(u64),
    Restart(u64),
}

impl Recovery {
    pub fn create(p: &Profile) -> Self {
        Self {
            creating_seed: true,
            step: if p.has_vault() {
                UnlockImport
            } else {
                Password
            },
            last_input: Some(Instant::now()),
            ..Self::default()
        }
    }

    pub fn backup_phrase(&self) -> Option<&bip39::Mnemonic> {
        if self.step == VerifyBackup {
            return None;
        }
        self.new_seed
            .as_ref()
            .map(NewSeed::phrase)
            .or(self.phrase.as_ref())
    }

    fn generate(&mut self, p: &Profile) -> Result<()> {
        let password = std::mem::take(&mut self.input);
        self.new_seed = Some(p.prepare_seed(&password)?);
        self.last_input = Some(Instant::now());
        self.step = Backup;
        Ok(())
    }

    pub fn monero_plan(&self) -> MoneroPlan {
        match self.restore {
            None => MoneroPlan::Resume,
            Some(height) if self.resume => MoneroPlan::Restart(height),
            Some(height) => MoneroPlan::Start(height),
        }
    }

    pub fn exporting(&self) -> bool {
        !self.creating_seed && matches!(self.step, Export | Backup | Revealed | ConfirmCopy)
    }
    pub fn sensitive(&self) -> bool {
        matches!(
            self.step,
            Words
                | Password
                | Repeat
                | Authorize
                | Derive
                | UnlockImport
                | MoneroUnlock
                | Export
                | Backup
                | Revealed
                | ConfirmCopy
                | VerifyBackup
        )
    }
    pub fn expired(&self) -> bool {
        self.sensitive()
            && self
                .last_input
                .is_some_and(|t| t.elapsed() >= Duration::from_secs(120))
    }
    pub fn clear(&mut self) {
        self.editing_word = false;
        self.input.zeroize()
    }
    // Import never renders word contents.
    pub fn word_grid(&self) -> WordGrid {
        let filled = self.input.split_ascii_whitespace().count();
        let slots = if self.step == VerifyBackup {
            3
        } else {
            WORD_SLOTS
        };
        let active = if self.input.ends_with(' ') && filled < slots {
            filled
        } else {
            filled.saturating_sub(1)
        };
        let typed = self.input.trim_end().rsplit(' ').next().map_or(0, str::len);
        let mut invalid = [false; WORD_SLOTS];
        for (i, word) in self.input.split_ascii_whitespace().enumerate() {
            invalid[i] = if self.editing_word && i == active && !self.input.ends_with(' ') {
                Language::English
                    .words_by_prefix_iter(word)
                    .next()
                    .is_none()
            } else {
                Language::English.find_word(word).is_none()
            };
        }
        WordGrid {
            invalid,
            filled,
            active,
            typed,
        }
    }

    pub fn input(&mut self, value: &str) -> Result<()> {
        if self.backup_phrase().is_some() {
            return Ok(());
        }
        if self.step == MoneroHeight {
            if self.input.len() + value.len() > 9 || !value.bytes().all(|b| b.is_ascii_digit()) {
                return Err("Enter a numeric block height");
            }
            self.input.push_str(value);
            return Ok(());
        }
        if !self.sensitive() && self.step != Challenge {
            return Ok(());
        }
        self.last_input = Some(Instant::now());
        let limit = match self.step {
            Words => 256,
            Challenge => 32,
            _ => 128,
        };
        if self.input.len() + value.len() > limit
            || !value.bytes().all(|b| {
                b.is_ascii_graphic() || b == b' ' || (self.step == Words && b.is_ascii_whitespace())
            })
        {
            self.clear();
            return Err("Input cleared. Check length and use ASCII.");
        }
        let remaining = 256 - self.input.len();
        self.input.reserve_exact(remaining);
        if !matches!(self.step, Words | VerifyBackup) {
            self.input.push_str(value);
            return Ok(());
        }
        self.editing_word = false;
        for c in value.chars() {
            if c.is_ascii_whitespace() {
                if !self.input.is_empty() && !self.input.ends_with(' ') {
                    self.input.push(' ');
                }
            } else {
                self.input.push(c);
            }
        }
        let count = self.input.split_ascii_whitespace().count();
        if self.step == VerifyBackup && count > 3 {
            self.clear();
            return Err("Input cleared. Enter only the three requested words.");
        }
        if count > WORD_SLOTS {
            self.clear();
            return Err("Input cleared. Use at most 24 words.");
        }
        Ok(())
    }
    pub fn poll(&mut self) {
        if let (Some(scan), Some(import)) = (&mut self.scan, &mut self.import) {
            self.tick = self.tick.wrapping_add(1);
            if scan.poll(import) == import.targets().len() {
                self.scan = None;
                self.step = Overview;
                self.cursor = 0;
            }
        }
    }
    pub fn progress(&self) -> Vec<mnyawa_wallet::watch::vault::NetworkProgress> {
        self.import.as_ref().expect("prepared import").progress()
    }

    pub fn targets(&self) -> &[Candidate] {
        self.import.as_ref().expect("prepared import").targets()
    }

    pub fn preview(&self) -> [&Candidate; 3] {
        ["btc", "eth", "sol"].map(|slug| {
            self.targets()
                .iter()
                .find(|c| {
                    c.network.slug == slug
                        && (slug != "btc" || c.path.starts_with("m/84'/0'/0'/0/"))
                })
                .expect("preview paths in the scan")
        })
    }

    pub fn password_prompt(&self) -> Option<(&'static str, bool)> {
        let label = match self.step {
            Password => "Create a vault password",
            Repeat => "Confirm your vault password",
            UnlockImport => "Global vault password required",
            Export | Authorize | Derive | MoneroUnlock => "Vault password required",
            _ => return None,
        };
        Some((label, self.input.is_empty()))
    }

    pub fn lines(&self, p: &Profile, index: usize) -> String {
        match self.step {
            Export => "Export seed phrase\n\nAnyone with these words controls the wallet.\nCheck your surroundings and stop recording.\n\nEnter opens a masked grid for 120 seconds.".into(),
            Backup | Revealed | ConfirmCopy => unreachable!("Dedicated backup view"),
            MoneroHeight => format!(
                "Monero · Cake Wallet BIP39\nPrimary address only. No subaddresses.\n\nRestore height  {}▏\n{}\n0 scans all blocks. This can take days.\nA late start misses earlier payments.",
                self.input.as_str(),
                if self.resume {
                    "Restart replaces your checkpoint.\nLeave blank to resume instead."
                } else {
                    "Start before your first payment."
                }
            ),
            MoneroConfirm => unreachable!("Dedicated scan confirmation"),
            MoneroUnlock => "Monero · Unlock for one scan\nEnter starts the scan.".into(),
            Words => unreachable!("Word entry uses the masked grid"),
            VerifyBackup => {
                let positions = self.new_seed.as_ref().unwrap().positions();
                let grid = self.word_grid();
                let mut text = String::from("Verify your backup\nEnter these words in order. Use spaces.\n\n");
                for (i, position) in positions.into_iter().enumerate() {
                    let field = if grid.active == i {
                        format!("{}▏", "•".repeat(if grid.filled > i { grid.typed.min(8) } else { 0 }))
                    } else if grid.filled > i {
                        "••••".into()
                    } else {
                        "________".into()
                    };
                    text.push_str(&format!("  Word {position:>2}   {field}\n"));
                }
                text.push_str("\nEnter saves the empty wallet locally.\nNo network scan.");
                text
            }
            UnlockImport if self.creating_seed => "Create a new 12-word wallet offline.\nUse your existing vault password.\nTest only. Never deposit funds.".into(),
            UnlockImport => "Use the same password for every seed wallet.\nUnlock once to encrypt this import.".into(),
            Password | Repeat => "One password for all groups and seed wallets.\n12–128 printable ASCII characters.\nKeep it separate from your phrase.\n\nLost password? Restore from your backup.".into(),
            Preview | Details => unreachable!("Address review uses the scan targets"),
            Scanning | Overview => unreachable!("Network grid"),
            Results => {
                let import = self.import.as_ref().unwrap();
                let total = import.targets().len();
                let failed = import.failures().count();
                let funded = import.funded();
                let mut summary = format!(
                    "Results · {funded} funded · {failed} failed\n{} zero · existing entries skipped on save\n",
                    total - funded - failed
                );
                if import.names_incomplete {
                    summary.push_str("NEAR name lookup incomplete.\n")
                }
                if let Some((c, status)) = import.results().nth(self.cursor) {
                    summary.push_str(&format!(
                        "\n{}/{} · {}\n{status}\n{}\n{}\n",
                        self.cursor + 1,
                        failed + funded,
                        c.network.name,
                        c.path,
                        c.address
                    ));
                }
                let prompt = if funded > 0 {
                    "\nSave vault and fetch USD prices + 24h change?\nReopening refreshes balances and prices."
                } else {
                    "\nPress e to save an empty wallet."
                };
                summary.push_str(prompt);
                summary
            }
            Challenge => format!(
                "Offline ownership proof · {}\n{}\n\nEnter a public challenge (8–32 letters or digits).\n\n{}▏",
                p.accounts()[index].chain().name,
                p.accounts()[index].address(),
                *self.input
            ),
            PickContract => unreachable!("Contract picker"),
            Derive => "Derive the first unsaved receiving address.\nReview it before saving or fetching data.".into(),
            Authorize => {
                let c = p.accounts()[index].candidate().unwrap();
                format!(
                    "Sign this offline statement?\n{}\nPath {}\nEnter signs once. No broadcast.",
                    c.statement(&self.challenge).unwrap(),
                    c.path
                )
            }
            Proof => {
                let proof = self.proof.as_ref().unwrap();
                format!(
                    "{}\nPublic key\n{}\nSignature\n{}\nChallenge · {}",
                    proof.algorithm, proof.public_key, proof.signature, self.challenge
                )
            }
        }
    }
}

impl App {
    pub(super) fn start_monero(&mut self, p: &Profile) {
        if self.monero.is_some() {
            self.message = "Monero scan already running".into();
            return;
        }
        let resume = p.monero_index((&self.group, &self.wallet)).is_some();
        self.recovery = Recovery {
            step: if resume { MoneroConfirm } else { MoneroHeight },
            resume,
            ..Recovery::default()
        };
        self.screen = Screen::Recovery;
    }
    pub(super) fn pause_monero(&mut self, p: &mut Profile) {
        if let Some(job) = self.monero.take() {
            self.message = match job.pause(p) {
                Ok(()) => "XMR paused. Press m on XMR to resume.",
                Err(e) => e,
            }
            .into();
        }
    }
    pub(super) fn poll_monero(&mut self, p: &mut Profile) -> Option<usize> {
        let job = self.monero.as_ref()?;
        if job.index(p).is_none() {
            self.monitor_open = false;
            self.monero = None;
            return None;
        }
        match job.poll(p) {
            Ok(Some(update)) if update.done => {
                self.monitor_open = false;
                self.monero = None;
                if p.accounts()[update.index].location() == self.location(p) {
                    return Some(update.index);
                }
            }
            Ok(_) => {}
            Err(e) => {
                self.monitor_open = false;
                self.monero = None;
                self.message = e.into();
            }
        }
        None
    }
    pub(super) fn recovery_key(&mut self, key: Key, p: &mut Profile) -> Result<Action> {
        let r = &mut self.recovery;
        if r.backup_phrase().is_some() {
            match (key, &r.step) {
                (Key::Char('u'), Backup) => r.step = Revealed,
                (Key::Char('u'), Revealed) => r.step = Backup,
                (Key::Enter, Revealed) if r.creating_seed => r.step = VerifyBackup,
                (Key::Char('c'), Backup | Revealed) if !r.creating_seed => r.step = ConfirmCopy,
                (Key::Char('y'), ConfirmCopy) => {
                    r.step = Backup;
                    return Ok(Action::CopySeed);
                }
                (_, ConfirmCopy) => r.step = Backup,
                _ => {}
            }
            return Ok(Action::Stay);
        }
        if r.step == VerifyBackup && key == Key::Tab {
            r.clear();
            r.step = Backup;
            return Ok(Action::Stay);
        }
        if key == Key::Enter
            && let Some((label, true)) = self.recovery.password_prompt()
        {
            return Err(match self.recovery.step {
                Password | Repeat => "Type a password before pressing Enter.",
                _ => label,
            });
        }
        if self.recovery.step == PickContract {
            let options = mnyawa_chains::recovery::contracts(self.selected(p));
            let r = &mut self.recovery;
            match key {
                Key::Up => r.cursor = r.cursor.saturating_sub(1),
                Key::Down if r.cursor + 1 < options.len() => r.cursor += 1,
                Key::Enter if r.cursor < options.len() => r.step = Derive,
                _ => {}
            }
            return Ok(Action::Stay);
        }
        if self.recovery.step == Derive && key == Key::Enter {
            let derived = p.derive_next(
                (&self.group, &self.wallet),
                self.selected(p),
                mnyawa_chains::recovery::contracts(self.selected(p))
                    .get(self.recovery.cursor)
                    .copied(),
                &self.recovery.input,
            );
            self.recovery.clear();
            let derived = derived?;
            self.address = derived.candidate().address.clone();
            self.derived = Some(derived);
            self.recovery = Recovery::default();
            self.screen = Screen::Review;
            return Ok(Action::Stay);
        }
        let r = &mut self.recovery;
        if r.step == MoneroConfirm {
            if key == Key::Char('y') {
                r.step = MoneroUnlock
            } else if key == Key::Char('r') && r.resume {
                r.step = MoneroHeight;
            }
            return Ok(Action::Stay);
        }
        if key == Key::Char('e') && matches!(r.step, Preview | Details | Overview | Results) {
            p.save_empty_import(r.import.as_ref().unwrap(), &self.group, &self.wallet)?;
            self.select_saved_wallet(p);
            self.message = "Wallet saved. Press Enter to add an account.".into();
            return Ok(Action::Stay);
        }
        if matches!(r.step, Preview | Details) {
            match key {
                Key::Tab | Key::BackTab => {
                    r.step = if r.step == Preview { Details } else { Preview };
                    return Ok(Action::Stay);
                }
                Key::Char('y') => {
                    r.scan = Some(Scan::start(r.targets())?);
                    r.step = Scanning;
                    return Ok(Action::Stay);
                }
                _ => {}
            }
        }
        if r.step == Preview {
            return Ok(Action::Stay);
        }
        if r.step == Overview && matches!(key, Key::Tab | Key::Enter) {
            r.step = Results;
            return Ok(Action::Stay);
        }
        if r.step == Results && matches!(key, Key::Tab | Key::BackTab) {
            r.step = Overview;
            return Ok(Action::Stay);
        }
        if matches!(r.step, Details | Results | Overview) {
            let import = r.import.as_ref().unwrap();
            let count = if r.step == Details {
                import.targets().len()
            } else {
                import.results().count()
            };
            match key {
                Key::Up => r.cursor = r.cursor.saturating_sub(1),
                Key::PageUp => r.cursor = r.cursor.saturating_sub(10),
                Key::PageDown => r.cursor = (r.cursor + 10).min(count.saturating_sub(1)),
                Key::Down if r.cursor + 1 < count => r.cursor += 1,
                Key::Home => r.cursor = 0,
                Key::End => r.cursor = count.saturating_sub(1),
                Key::Char('s') if matches!(r.step, Results | Overview) => {
                    if import.funded() == 0 {
                        return Err("Nothing saved. Press e to save empty.");
                    }
                    let first = p.save_funded(import, &self.group, &self.wallet)?;
                    self.opened(p, first);
                    return Ok(Action::FetchPrices);
                }
                _ => {}
            }
            return Ok(Action::Stay);
        }
        if matches!(r.step, Scanning | Proof) {
            return Ok(Action::Stay);
        }
        r.last_input = Some(Instant::now());
        match key {
            Key::Char(c) => {
                r.input(c.encode_utf8(&mut [0; 4]))?;
                r.editing_word = r.step == Words && !c.is_ascii_whitespace();
            }
            Key::Backspace => {
                r.input.pop();
                r.editing_word = r.step == Words;
            }
            Key::Enter => match r.step {
                VerifyBackup => {
                    let answers = std::mem::take(&mut r.input);
                    p.save_new_seed(
                        r.new_seed.as_ref().unwrap(),
                        &self.group,
                        &self.wallet,
                        &answers,
                    )?;
                    self.select_saved_wallet(p);
                    self.message = "Wallet saved. Press Enter to add an account.".into();
                }
                MoneroHeight => {
                    r.restore = if r.resume && r.input.is_empty() {
                        None
                    } else {
                        Some(
                            r.input
                                .parse::<u64>()
                                .ok()
                                .filter(|v| *v < 500_000_000)
                                .ok_or("Enter a restore height or 0 for all blocks.")?,
                        )
                    };
                    r.clear();
                    r.step = MoneroConfirm;
                }
                Export => {
                    let phrase = p.export_seed((&self.group, &self.wallet), &r.input);
                    r.clear();
                    r.phrase = Some(phrase?);
                    r.last_input = Some(Instant::now());
                    r.step = Backup;
                }
                MoneroUnlock => {
                    let job = p.start_monero(
                        (&self.group, &self.wallet),
                        std::mem::take(&mut r.input),
                        r.restore,
                    );
                    let (index, job) = job?;
                    self.opened(p, index);
                    self.monero = Some(job);
                }
                Words => {
                    r.editing_word = false;
                    if r.word_grid().invalid.contains(&true) {
                        return Err("Correct the marked words before continuing.");
                    }
                    let result = entropy(&r.input);
                    r.clear();
                    r.entropy = result?;
                    r.step = if p.has_vault() {
                        UnlockImport
                    } else {
                        Password
                    };
                }
                UnlockImport if r.creating_seed => r.generate(p)?,
                UnlockImport => {
                    let import = p.prepare_import(&r.entropy, &r.input);
                    r.clear();
                    r.import = Some(import?);
                    r.entropy.zeroize();
                    r.step = Preview;
                }
                Password => {
                    if r.input.len() < 12 || r.input.trim().is_empty() {
                        r.clear();
                        return Err("Use at least 12 characters");
                    }
                    r.password = std::mem::take(&mut r.input);
                    r.step = Repeat;
                }
                Repeat => {
                    let matches = r.input == r.password;
                    r.password.zeroize();
                    r.step = Password;
                    if !matches {
                        r.clear();
                        return Err("Passwords differ. Create a password again.");
                    }
                    if r.creating_seed {
                        r.generate(p)?;
                        return Ok(Action::Stay);
                    }
                    let import = p.prepare_import(&r.entropy, &r.input);
                    r.clear();
                    r.entropy.zeroize();
                    r.step = Words;
                    r.import = Some(import?);
                    r.step = Preview;
                }
                Challenge => {
                    p.accounts()[self.account]
                        .candidate()
                        .unwrap()
                        .statement(&r.input)?;
                    r.challenge = r.input.to_string();
                    r.clear();
                    r.step = Authorize;
                }
                Authorize => {
                    let proof = p.prove(self.account, &r.input, &r.challenge);
                    r.clear();
                    r.proof = Some(proof?);
                    r.step = Proof;
                }
                _ => {}
            },
            _ => {}
        }
        Ok(Action::Stay)
    }

    pub(super) fn cancel_sensitive(&mut self) {
        if self.screen == Screen::Recovery && self.recovery.sensitive() {
            self.home();
            self.message = "Locked. Secret input cleared.".into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::render;
    use super::*;
    use std::fs;

    fn check_window_switch(app: &mut App, step: Step) {
        use crossterm::event::Event;
        let deadline = app.recovery.last_input;
        for event in [
            Event::FocusLost,
            Event::Resize(49, 20),
            Event::Resize(80, 24),
            Event::FocusGained,
        ] {
            assert!(app.terminal_input(event).is_none());
            assert_eq!(app.screen, Screen::Recovery);
            assert!(app.recovery.step == step);
            assert_eq!(app.recovery.last_input, deadline);
        }
    }

    #[test]
    fn create_seed_offline_verify_backup_then_open_empty_wallet() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Enter, &mut p);
        app.key(Key::Enter, &mut p);
        let menu = render(&app, &p, 50, 21);
        assert!(menu.contains("Create Seed Phrase Wallet") && menu.contains("Generate 12 words"));
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == Password);
        let password = Zeroizing::new("x".repeat(18));
        app.input(&password);
        app.key(Key::Enter, &mut p);
        app.input("mismatch");
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == Password && app.recovery.password.is_empty());
        for _ in 0..2 {
            app.input(&password);
            app.key(Key::Enter, &mut p);
        }
        assert!(app.recovery.step == Backup);
        assert!(app.recovery.input.is_empty() && app.recovery.password.is_empty());
        assert!(!p.has_vault() && p.wallets().is_empty());
        check_window_switch(&mut app, Backup);
        assert!(render(&app, &p, 50, 21).contains("12 ••••"));
        app.key(Key::Char('c'), &mut p);
        assert!(app.recovery.step == Backup);
        app.key(Key::Char('u'), &mut p);
        check_window_switch(&mut app, Revealed);
        let seed = app.recovery.new_seed.as_ref().unwrap();
        let visible = Zeroizing::new(render(&app, &p, 50, 21));
        assert!(seed.phrase().words().all(|word| visible.contains(word)));
        let mut answers = Zeroizing::new(String::with_capacity(32));
        for position in seed.positions() {
            answers.push_str(seed.phrase().words().nth(position - 1).unwrap());
            answers.push(' ');
        }
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == VerifyBackup);
        assert!(app.recovery.backup_phrase().is_none());
        app.input("wrong");
        app.key(Key::Enter, &mut p);
        assert!(app.message.contains("did not match") && app.recovery.input.is_empty());
        assert!(!p.has_vault() && !dir.path().join("watch.json").exists());
        app.key(Key::Tab, &mut p);
        assert!(app.recovery.step == Backup);
        app.key(Key::Char('u'), &mut p);
        app.key(Key::Enter, &mut p);
        app.input(&answers);
        assert!(render(&app, &p, 50, 21).contains("Verify your backup"));
        assert!(matches!(app.key(Key::Enter, &mut p), Action::Stay));
        assert_eq!(app.screen, Screen::Wallets);
        assert!(app.recovery.new_seed.is_none() && app.recovery.input.is_empty());
        assert!(p.accounts().is_empty() && p.is_seed_wallet(("Main", "BIP39")));
        app.key(Key::Enter, &mut p);
        assert_eq!(app.screen, Screen::Networks);
        app.input("xmr");
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == MoneroHeight && app.monero.is_none());

        app.home();
        app.start_wallet("Main");
        app.input("Second");
        app.key(Key::Enter, &mut p);
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == UnlockImport);
        app.input("wrong");
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.new_seed.is_none() && app.recovery.input.is_empty());
        app.input(&password);
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == Backup);
        app.key(Key::Esc, &mut p);
        assert_eq!(p.wallets().len(), 1);
    }

    #[test]
    fn unsaved_seed_is_cleared_on_cancel_and_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let p = &mut Profile::open(dir.path()).unwrap();
        for cancel in [true, false] {
            let mut app = App {
                screen: Screen::Recovery,
                recovery: Recovery::create(p),
                ..App::default()
            };
            for _ in 0..2 {
                app.input(&"x".repeat(18));
                app.key(Key::Enter, p);
            }
            assert!(app.recovery.new_seed.is_some());
            app.key(Key::Char('u'), p);
            if cancel {
                app.key(Key::Esc, p);
            } else {
                app.recovery.last_input = Some(Instant::now() - Duration::from_secs(121));
                assert!(app.recovery.expired());
                assert!(
                    app.terminal_input(crossterm::event::Event::FocusGained)
                        .is_none()
                );
            }
            assert!(app.recovery.new_seed.is_none() && !p.has_vault());
            assert!(!dir.path().join("watch.json").exists());
        }
    }

    #[test]
    fn export_highlighted_seed_is_masked_until_revealed_and_locks_again() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("watch.json"),br#"{"version":6,"seeds":[{"group":"Work","wallet":"Seed","salt":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}],"accounts":[{"group":"Main","wallet":"Public","network":"near","address":"public-fixture.near"},{"group":"Work","wallet":"Seed","network":"near","address":"seed-fixture.near"}]}"#).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut app = App::default();
        app.key(Key::Char('w'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("Watch Only Wallet"));
        assert!(!render(&app, &p, 50, 21).contains("Export seed phrase"));
        app.key(Key::Char('x'), &mut p);
        assert_eq!(app.screen, Screen::Wallets);
        assert!(app.message.contains("Watch-only"));
        for _ in 0..3 {
            app.key(Key::Down, &mut p);
        }
        assert!(render(&app, &p, 50, 21).contains("Seed Phrase Wallet"));
        assert!(render(&app, &p, 50, 21).contains("[x] Export seed phrase"));
        app.key(Key::Char('x'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("Work / Seed"));
        let prompt = render(&app, &p, 50, 21);
        assert!(
            prompt.contains("Vault password required") && prompt.contains("Type password here")
        );
        app.key(Key::Enter, &mut p);
        assert!(app.message.contains("password required"));
        let password = Zeroizing::new("x".repeat(18));
        let entropy = Zeroizing::new([0; 32]);
        let bytes = mnyawa_wallet::seal::encrypt(&*entropy, &password, [0; 16], [0; 24]).unwrap();
        fs::write(
            dir.path()
                .join("vault-v1-00000000000000000000000000000000.bin"),
            bytes,
        )
        .unwrap();
        app.input("wrong");
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.phrase.is_none() && app.recovery.input.is_empty());
        assert!(app.message.contains("Cannot unlock"));
        app.input(&password);
        let filled = render(&app, &p, 50, 21);
        assert!(filled.contains("••••") && !filled.contains(password.as_str()));
        assert!(!filled.contains("Type password here"));
        app.key(Key::Enter, &mut p);
        assert!(app.recovery.step == Backup && app.recovery.input.is_empty());
        check_window_switch(&mut app, Backup);
        let expected = bip39::Mnemonic::from_entropy(&*entropy).unwrap();
        let masked = render(&app, &p, 50, 21);
        assert!(masked.contains("24 ••••") && masked.contains("[u] Unmask"));
        assert!(expected.words().all(|w| !masked.contains(w)));
        app.key(Key::Char('u'), &mut p);
        check_window_switch(&mut app, Revealed);
        for (width, height) in [(50, 21), (92, 30)] {
            let visible = Zeroizing::new(render(&app, &p, width, height));
            assert!(expected.words().all(|w| visible.contains(w)));
            assert!(visible.contains("[u] Mask"));
        }
        app.key(Key::Char('u'), &mut p);
        assert!(app.recovery.step == Backup);
        app.key(Key::Char('c'), &mut p);
        assert!(render(&app, &p, 50, 21).contains("clipboard history"));
        assert!(matches!(app.key(Key::Char('n'), &mut p), Action::Stay));
        assert!(matches!(app.key(Key::Char('y'), &mut p), Action::Stay));
        app.key(Key::Char('c'), &mut p);
        assert!(matches!(app.key(Key::Char('y'), &mut p), Action::CopySeed));
        app.key(Key::Esc, &mut p);
        assert!(app.recovery.phrase.is_none());
        assert_eq!(app.screen, Screen::Wallets);
        assert_eq!(app.cursor, 5);
        assert_eq!(app.account, 0);
        app.key(Key::Char('x'), &mut p);
        assert!(app.recovery.step == Export);
        app.recovery.phrase = Some(expected);
        app.recovery.step = Revealed;
        app.recovery.last_input = Some(Instant::now() - Duration::from_secs(121));
        assert!(app.recovery.expired());
        app.cancel_sensitive();
        assert!(app.recovery.phrase.is_none());
        assert_eq!(app.screen, Screen::Home);
    }
}

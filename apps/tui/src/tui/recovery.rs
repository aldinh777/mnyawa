use super::{Action, App, Key, Profile, Result, Screen};
use bip39::Language;
use mnyawa_chains::recovery::{Candidate, Proof, entropy};
use mnyawa_wallet::watch::vault::{Import, Scan};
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
    scan: Option<Scan>,
    resume: bool,
    restore: Option<u64>,
    pub tick: usize,
    pub cursor: usize,
    challenge: String,
    proof: Option<Proof>,
    last_input: Option<Instant>,
}

impl Recovery {
    pub fn sensitive(&self) -> bool {
        matches!(
            self.step,
            Words | Password | Repeat | Authorize | Derive | UnlockImport | MoneroUnlock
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
    // Keep word contents out of the render tree.
    pub fn word_grid(&self) -> WordGrid {
        let filled = self.input.split_ascii_whitespace().count();
        let active = if self.input.ends_with(' ') && filled < WORD_SLOTS {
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
        if self.step != Words {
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
        if self.input.split_ascii_whitespace().count() > WORD_SLOTS {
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

    pub fn lines(&self, p: &Profile, index: usize) -> String {
        let entered = if self.input.is_empty() {
            "Empty"
        } else {
            "Hidden input ••••"
        };
        match self.step {
            MoneroHeight => format!(
                "Monero · Cake Wallet BIP39\nPrimary address only. No subaddresses.\n\nRestore height  {}▏\n{}\n0 scans all blocks. This can take days.\nA late start misses earlier payments.",
                self.input.as_str(),
                if self.resume {
                    "Restart replaces your checkpoint.\nLeave blank to resume instead."
                } else {
                    "Start before your first payment."
                }
            ),
            MoneroConfirm => format!(
                "Scan Monero · primary address only?\n{}\n{}\nNode sees your IP and block range.\nKeys and address stay on this device.\n\nSave address and balance in plaintext.\nEncrypt scan progress. No auto-scan.\nIncludes locked funds. Excludes mempool.",
                self.restore.map_or_else(
                    || "Resume at the next unscanned block.\n[r] Restart from a different height"
                        .into(),
                    |h| if self.resume {
                        format!("Replace progress from block {h}")
                    } else {
                        format!("Start at block {h}")
                    }
                ),
                mnyawa_chains::monero::NODE
            ),
            MoneroUnlock => format!(
                "Monero · Unlock for one scan\nVault password · {entered}\n\nEnter starts the scan."
            ),
            Words => unreachable!("Word entry uses the masked grid"),
            UnlockImport => format!(
                "Global vault password · {entered}\n\nUse the same password for every seed wallet.\nUnlock once to encrypt this import."
            ),
            Password | Repeat => format!(
                "{} global vault password\nAll groups and seed wallets\n12–128 printable ASCII characters\nKeep it separate from your phrase.\n\n{entered}\n\nLost password? Restore from your backup.",
                if self.step == Password {
                    "Create"
                } else {
                    "Repeat"
                }
            ),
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
                    "\nNothing saved. Esc to exit."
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
            Derive => format!(
                "Vault password · {entered}\n\nDerive the first unsaved receiving address.\nReview it before saving or fetching data."
            ),
            Authorize => {
                let c = p.accounts()[index].candidate().unwrap();
                format!(
                    "Sign this offline statement?\n\n{}\n\nPath {}\nVault password · {entered}\nEnter signs once. No broadcast.",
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
                        return Err("No funded addresses. Nothing saved.");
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
                    r.clear();
                    r.step = Password;
                    if !matches {
                        r.password.zeroize();
                        return Err("Passwords differ. Create a password again.");
                    }
                    let import = p.prepare_import(&r.entropy, &r.password);
                    r.password.zeroize();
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

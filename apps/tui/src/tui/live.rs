use super::{App, Profile, Result, Screen};
use mnyawa_wallet::watch::{Readings, Target};
use std::{
    collections::VecDeque,
    thread::{self, JoinHandle},
};

#[derive(Default)]
pub(super) struct Live {
    pending: VecDeque<Target>,
    running: Vec<(Target, JoinHandle<Result<Readings>>)>,
    errors: usize,
    total: usize,
}

impl Live {
    pub(super) fn begin(&mut self, p: &Profile, indices: Vec<usize>) {
        self.errors = 0;
        self.pending = indices
            .into_iter()
            .map(|i| p.accounts()[i].target())
            .filter(|target| !self.running.iter().any(|(t, _)| t == target))
            .collect();
        self.total = self.pending.len() + self.running.len();
    }

    pub(super) fn add(&mut self, p: &Profile, index: usize) {
        if !self.busy() {
            self.begin(p, vec![index]);
            return;
        }
        let account = &p.accounts()[index];
        self.pending.retain(|t| {
            p.accounts()
                .iter()
                .any(|a| t.matches(a) && a.location() == account.location())
        });
        self.pending.push_front(account.target());
        self.total = self.pending.len() + self.running.len();
    }

    pub(super) fn busy(&self) -> bool {
        !self.pending.is_empty() || !self.running.is_empty()
    }

    pub(super) fn poll(&mut self, p: &mut Profile, app: &mut App) {
        self.poll_with(p, app, Target::fetch);
    }

    fn poll_with(
        &mut self,
        p: &mut Profile,
        app: &mut App,
        fetch: fn(&Target) -> Result<Readings>,
    ) {
        if !self.busy() {
            return;
        }
        let current = |t: &Target, p: &Profile| {
            p.accounts()
                .iter()
                .any(|a| a.location() == app.location(p) && t.matches(a))
        };
        for i in (0..self.running.len()).rev() {
            if !self.running[i].1.is_finished() {
                continue;
            }
            let (target, job) = self.running.swap_remove(i);
            if current(&target, p) {
                let result = job
                    .join()
                    .unwrap_or(Err("Lookup failed"))
                    .and_then(|v| p.apply(&target, v));
                if !matches!(result, Ok(errors) if errors.is_empty()) {
                    self.errors += 1;
                }
            }
        }
        while self.running.len() < 4 {
            let Some(target) = self.pending.pop_front() else {
                break;
            };
            if current(&target, p) {
                let request = target.clone();
                self.running
                    .push((target, thread::spawn(move || fetch(&request))));
            }
        }
        if app.screen == Screen::Home && !p.accounts().is_empty() {
            let done = self.total - self.pending.len() - self.running.len();
            app.message = if self.busy() {
                format!("Refreshing wallet · {done}/{}", self.total)
            } else if self.errors > 0 {
                format!("Wallet · {} assets with errors", self.errors)
            } else {
                "Wallet updated".into()
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::wallet_indices;

    #[test]
    fn switching_replaces_pending_targets_and_ignores_old_results() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = crate::NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        for i in 0..6 {
            p.import(near, format!("sample-{i}.near")).unwrap();
        }
        p.import_into(near, "another.near".into(), "Main", "Other")
            .unwrap();
        let mut app = App::default();
        let mut live = Live::default();
        live.begin(&p, wallet_indices(&app, &p));
        let fail = |_: &Target| Err("synthetic failure");
        live.poll_with(&mut p, &mut app, fail);
        assert_eq!(live.running.len(), 4);
        assert_eq!(live.pending.len(), 2);
        app.account = 6;
        live.begin(&p, wallet_indices(&app, &p));
        assert_eq!(live.pending.len(), 1);
        assert!(live.pending[0].matches(&p.accounts()[6]));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while live.busy() {
            assert!(std::time::Instant::now() < deadline);
            live.poll_with(&mut p, &mut app, fail);
            thread::yield_now();
        }
        assert_eq!(live.errors, 1);
        live.poll_with(&mut p, &mut app, fail);
        assert!(!live.busy());
    }
}

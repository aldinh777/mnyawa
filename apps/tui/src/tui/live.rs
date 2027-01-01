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
    cache_failed: bool,
    total: usize,
    prices_only: bool,
    selected_only: bool,
}

impl Live {
    pub(super) fn begin(&mut self, p: &Profile, indices: Vec<usize>) {
        self.queue(
            indices.into_iter().flat_map(|i| {
                let a = &p.accounts()[i];
                std::iter::once(a.portfolio_target()).chain(a.token_targets())
            }),
            false,
        );
    }

    pub(super) fn selected(&mut self, p: &Profile, app: &App) {
        let account = &p.accounts()[app.account];
        if let Some(target) = app.token.and_then(|i| account.token_targets().nth(i)) {
            self.queue(std::iter::once(target), false);
        } else {
            // Automatic Hyperliquid positions share the account lookup.
            self.begin(p, vec![app.account]);
        }
        self.selected_only = true;
    }

    pub(super) fn prices(&mut self, targets: Vec<Target>) {
        self.queue(targets.into_iter(), true);
    }

    fn queue(&mut self, targets: impl Iterator<Item = Target>, prices_only: bool) {
        self.selected_only = false;
        self.errors = 0;
        self.cache_failed = false;
        self.prices_only = prices_only;
        self.pending = targets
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
        self.prices_only = false;
        self.pending.push_front(account.portfolio_target());
        self.total = self.pending.len() + self.running.len();
    }

    pub(super) fn add_price(&mut self, target: Target) {
        if !self.busy() {
            self.prices(vec![target]);
        } else if !self.pending.contains(&target) && !self.running.iter().any(|(t, _)| t == &target)
        {
            self.pending.push_front(target);
            self.total += 1;
        }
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
        let current = |t: &Target, p: &Profile, app: &App| {
            p.accounts()
                .iter()
                .any(|a| a.location() == app.location(p) && t.matches(a))
        };
        for i in (0..self.running.len()).rev() {
            if !self.running[i].1.is_finished() {
                continue;
            }
            let (target, job) = self.running.swap_remove(i);
            if current(&target, p, app) {
                let selected = app
                    .token
                    .and_then(|i| p.accounts().get(app.account)?.tokens().get(i))
                    .filter(|t| t.hyper_kind().is_some())
                    .map(|t| t.id().to_owned());
                match job.join().unwrap_or(Err("Lookup failed")) {
                    Err(_) => self.errors += 1,
                    Ok(v) => match p.apply(&target, v) {
                        Err(_) => self.cache_failed = true,
                        Ok(errors) if !errors.is_empty() => self.errors += 1,
                        _ => {}
                    },
                }
                if let Some(id) = selected {
                    app.token = p.accounts()[app.account]
                        .tokens()
                        .iter()
                        .position(|t| t.id() == id);
                    if app.token.is_none() {
                        app.details = None;
                    }
                }
            }
        }
        while self.running.len() < 4 {
            let Some(target) = self.pending.pop_front() else {
                break;
            };
            if current(&target, p, app) {
                let request = target.clone();
                self.running
                    .push((target, thread::spawn(move || fetch(&request))));
            }
        }
        if app.screen == Screen::Home && !p.accounts().is_empty() {
            let done = self.total - self.pending.len() - self.running.len();
            app.message = if self.busy() {
                let label = if self.prices_only {
                    "Fetching prices"
                } else if self.selected_only {
                    "Refreshing selection"
                } else {
                    "Refreshing wallet"
                };
                format!("{label} · {done}/{}", self.total)
            } else if self.cache_failed {
                "Cache write failed · check local storage".into()
            } else if self.errors > 0 {
                format!("Refresh errors · {}", self.errors)
            } else if self.prices_only {
                "Wallet saved · prices updated".into()
            } else if self.selected_only {
                "Selection refreshed".into()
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
    fn selected_refresh_limits_targets_even_when_folded() {
        let dir = tempfile::tempdir().unwrap();
        let data=br#"{"version":16,"accounts":[
          {"group":"Main","wallet":"Test","network":"near","address":"sample.near",
          "tokens":[{"id":"sample.ft.near","symbol":"DEMO","decimals":6,"balance":{"value":"1","time":1}}]},
          {"group":"Main","wallet":"Test","network":"near","address":"other.near"}]}"#;
        std::fs::write(dir.path().join("watch.json"), data).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut live = Live::default();
        let mut app = App {
            token: Some(0),
            ..App::default()
        };
        let token = p.accounts()[0].token_targets().next().unwrap();
        live.selected(&p, &app);
        assert!(live.pending.len() == 1 && live.pending.front() == Some(&token));
        while live.busy() {
            live.poll_with(&mut p, &mut app, |_| Err("offline"));
            std::thread::yield_now();
        }
        assert_eq!(live.errors, 1);
        assert!(p.accounts()[0].tokens()[0].balance().is_some());
        app.token = None;
        p.toggle_tokens(0).unwrap();
        live.selected(&p, &app);
        assert!(live.pending == [p.accounts()[0].portfolio_target(), token]);
    }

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

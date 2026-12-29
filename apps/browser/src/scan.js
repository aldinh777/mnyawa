import { lookup } from './bridge.js';

// Keep checks for the same network serial, including NEAR key verification.
export async function scanBalances(core, candidates, signal, progress, send) {
  const batches = new Map();
  for (const target of candidates) {
    if (!batches.has(target.network)) batches.set(target.network, []);
    batches.get(target.network).push(target);
  }
  const pending = batches.entries();
  async function worker() {
    for (const [network, targets] of pending) {
      signal.throwIfAborted();
      const funded = [],
        failed = [];
      progress(network, { state: 'Checking' });
      for (const target of targets) {
        try {
          const balance = await lookup(core, 'balance', target, send, signal);
          if (balance.units !== '0') funded.push({ ...target, balance });
        } catch {
          signal.throwIfAborted();
          failed.push(target.path);
        }
        if (network === 'near') {
          try {
            const result = await lookup(core, 'names', target, send, signal);
            for (const match of result.matches) funded.push({ network, ...match });
            if (result.incomplete) failed.push('Linked names');
          } catch {
            signal.throwIfAborted();
            failed.push('Linked names');
          }
        }
      }
      signal.throwIfAborted();
      const state = funded.length
        ? failed.length
          ? 'Funded, partial'
          : 'Funded'
        : failed.length
          ? 'Unknown'
          : 'Zero';
      progress(network, { state, funded, failed });
    }
  }
  await Promise.all(Array.from({ length: 4 }, worker));
}

export function newAccounts(core, funded, accounts, group, wallet) {
  const additions = [];
  for (const item of funded) {
    const checked = core('scanAccount', {
      ...item,
      group,
      wallet,
      accounts: [...accounts, ...additions],
    });
    if (!checked.duplicate) additions.push({ ...checked, path: item.path, balance: item.balance });
  }
  return additions;
}

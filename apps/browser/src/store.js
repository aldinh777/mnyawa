export function recordId(record) {
  if (!(record instanceof Uint8Array) || record.length !== 90 || record[0] !== 1)
    throw new Error('Invalid seed vault. Existing data was preserved.');
  return Array.from(record.subarray(1, 17), (b) => b.toString(16).padStart(2, '0')).join('');
}

// Profile, avatar and vault edits share a revision and commit together across tabs.
export async function storage() {
  const db = await new Promise((resolve, reject) => {
    const open = indexedDB.open('mnyawa-watch', 3);
    open.onupgradeneeded = (event) => {
      if (event.oldVersion === 0) open.result.createObjectStore('profiles');
      if (event.oldVersion < 2) open.result.createObjectStore('vaults');
      open.result.createObjectStore('avatars');
    };
    open.onerror = open.onblocked = reject;
    open.onsuccess = () => resolve(open.result);
  });
  db.onversionchange = () => db.close();
  let revision = 0;
  function transaction(accounts, menu, change) {
    return new Promise((resolve, reject) => {
      const tx = db.transaction(['profiles', 'vaults', 'avatars'], 'readwrite');
      const table = tx.objectStore('profiles');
      const vaults = tx.objectStore('vaults');
      const read = table.get('watch');
      let value;
      tx.onabort = () => reject(new Error('Storage unavailable or changed. Reload this tab.'));
      tx.oncomplete = () => {
        revision = value.revision;
        resolve(
          value.menu === undefined
            ? value.accounts
            : { accounts: value.accounts, menu: value.menu },
        );
      };
      read.onsuccess = () => {
        value = read.result === undefined ? { revision: 0, accounts: [] } : read.result;
        if (!value || !Number.isSafeInteger(value.revision) || !Array.isArray(value.accounts)) {
          tx.abort();
          return;
        }
        if (accounts === undefined) {
          table.put(1, 'write-test');
          table.delete('write-test');
        } else {
          if (value.revision !== revision) return tx.abort();
          if (change?.add) {
            const id = recordId(change.add);
            vaults.add(change.add, id);
            const verify = vaults.get(id);
            verify.onsuccess = () => {
              if (
                !(verify.result instanceof Uint8Array) ||
                !change.add.every((v, i) => v === verify.result[i])
              )
                tx.abort();
            };
          }
          if (change?.remove) vaults.delete(change.remove);
          // Keep ciphertext out of the portfolio bridge. Commit it with the row and revision.
          const scans = new Set(accounts.filter((a) => a.network === 'xmr').map((a) => a.scanId));
          const before = new Set(value.accounts.filter((a) => a.network === 'xmr').map((a) => a.scanId));
          for (const id of before) if (!scans.has(id)) table.delete('xmr:' + id);
          for (const id of scans) if (!before.has(id) && change?.scan?.id !== id) return tx.abort();
          if (change?.scan) {
            const { id, bytes } = change.scan;
            if (!scans.has(id) || !(bytes instanceof Uint8Array) || bytes.length < 40) return tx.abort();
            table.put(bytes, 'xmr:' + id);
          }
          const avatars = tx.objectStore('avatars');
          const next = new Set(menu?.avatars?.map((a) => a.id));
          const previous = new Set(value.menu?.avatars?.map((a) => a.id));
          for (const id of previous) {
            if (!next.has(id)) avatars.delete(id);
          }
          for (const id of next) {
            if (previous.has(id)) continue;
            if (id !== change?.avatar?.id || !(change.avatar.blob instanceof Blob)) return tx.abort();
            avatars.add(change.avatar.blob, id);
          }
          value = { revision: revision + 1, accounts, menu };
          table.put(value, 'watch');
        }
        const keys = vaults.getAllKeys();
        keys.onsuccess = () => {
          const seeds = value.menu?.seeds ?? [];
          if (
            !Array.isArray(seeds) ||
            keys.result.length !== seeds.length ||
            !seeds.every((s) => keys.result.includes(s?.id))
          )
            tx.abort();
        };
      };
    });
  }
  transaction.readScan = (id) => new Promise((resolve, reject) => {
    const read = db.transaction('profiles').objectStore('profiles').get('xmr:' + id);
    read.onerror = () => reject(new Error('Cannot read Monero progress.'));
    read.onsuccess = () => {
      if (read.result instanceof Uint8Array && read.result.length >= 40) resolve(read.result);
      else reject(new Error('Missing Monero progress. Restart from a restore height.'));
    };
  });
  transaction.readAvatar = (id) =>
    new Promise((resolve, reject) => {
      const read = db.transaction('avatars').objectStore('avatars').get(id);
      read.onerror = () => reject(new Error('Cannot read this avatar.'));
      read.onsuccess = () => resolve(read.result);
    });
  transaction.readVault = (id) =>
    new Promise((resolve, reject) => {
      const read = db.transaction('vaults').objectStore('vaults').get(id);
      read.onerror = () => reject(new Error('Cannot read this vault.'));
      read.onsuccess = () => {
        try {
          if (recordId(read.result) !== id) throw new Error('Vault identity mismatch.');
          resolve(read.result);
        } catch (e) {
          reject(e);
        }
      };
    });
  return transaction;
}

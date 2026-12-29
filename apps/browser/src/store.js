export function recordId(record) {
  if (!(record instanceof Uint8Array) || record.length !== 90 || record[0] !== 1)
    throw new Error('Invalid seed vault. Existing data was preserved.');
  return Array.from(record.subarray(1, 17), (b) => b.toString(16).padStart(2, '0')).join('');
}

// Profile and vault edits share a revision and commit together across tabs.
export async function storage() {
  const db = await new Promise((resolve, reject) => {
    const open = indexedDB.open('mnyawa-watch', 2);
    open.onupgradeneeded = (event) => {
      if (event.oldVersion === 0) open.result.createObjectStore('profiles');
      open.result.createObjectStore('vaults');
    };
    open.onerror = open.onblocked = reject;
    open.onsuccess = () => resolve(open.result);
  });
  db.onversionchange = () => db.close();
  let revision = 0;
  function transaction(accounts, menu, change) {
    return new Promise((resolve, reject) => {
      const tx = db.transaction(['profiles', 'vaults'], 'readwrite');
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

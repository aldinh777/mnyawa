// Compare revisions inside a single read/write transaction to avoid lost updates
// when a second tab or a slow refresh is working on an older portfolio.
export async function storage() {
  const db = await new Promise((resolve, reject) => {
    const open = indexedDB.open('mnyawa-watch', 1);
    open.onupgradeneeded = () => open.result.createObjectStore('profiles');
    open.onerror = open.onblocked = reject;
    open.onsuccess = () => resolve(open.result);
  });
  db.onversionchange = () => db.close();
  let revision = 0;
  return function transaction(accounts) {
    return new Promise((resolve, reject) => {
      const tx = db.transaction('profiles', 'readwrite');
      const table = tx.objectStore('profiles');
      const read = table.get('watch');
      let value;
      tx.onabort = () => reject(new Error('Storage unavailable or changed. Reload this tab.'));
      tx.oncomplete = () => {
        revision = value.revision;
        resolve(value.accounts);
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
          if (value.revision !== revision) {
            tx.abort();
            return;
          }
          value = { revision: revision + 1, accounts };
          table.put(value, 'watch');
        }
      };
    });
  };
}

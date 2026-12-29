import themes from '../../../brand/themes.json' with { type: 'json' };

export { themes };

const previous = new Map([
  ['dark', 'mnyala:dark'],
  ['ember', 'mnyala:dark'],
  ['light', 'mnyala:light'],
  ['paper', 'mnyala:light'],
  ['lagoon', 'hyperliquid:dark'],
  ['midnight', 'phantom:dark'],
]);

export function savedTheme(value) {
  const key = previous.get(value) ?? value;
  for (const { id } of themes) {
    for (const mode of ['dark', 'light']) {
      if (key === id + ':' + mode) return { id, mode };
    }
  }
  return { id: 'mnyala', mode: 'dark' };
}

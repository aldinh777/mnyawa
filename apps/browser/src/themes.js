export const themes = [
  { id: 'ember', name: 'Ember', description: 'Charcoal & amber' },
  { id: 'lagoon', name: 'Lagoon', description: 'Deep teal & mint' },
  { id: 'midnight', name: 'Midnight', description: 'Lilac & ice blue' },
  { id: 'paper', name: 'Paper', description: 'Warm light' },
];

export function savedTheme(value) {
  if (value === 'dark') return 'ember';
  return themes.some((theme) => theme.id === value) ? value : 'paper';
}

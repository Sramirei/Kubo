const KEY = 'kubo:start-section';
// Browser storage can be unavailable; the preference then falls back to the default.
export function startSection(): string | null {
  try { return window.localStorage.getItem(KEY); } catch { return null; }
}
export function saveStartSection(value: string): boolean {
  try { window.localStorage.setItem(KEY, value); return true; } catch { return false; }
}

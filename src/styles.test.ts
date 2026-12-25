import { globSync, readFileSync } from 'node:fs';
import { expect, it } from 'vitest';

// Read from disk: Vitest replaces imported stylesheets with empty text.
const root = readFileSync('src/styles.css', 'utf8');
const sheets = globSync('src/**/*.css').map(path => readFileSync(path, 'utf8'));
const token = (name: string) => root.match(new RegExp(`--${name}: (#[0-9a-f]{6});`))?.[1] ?? '';

function luminance(hex: string) {
  const [red, green, blue] = [1, 3, 5].map(start => {
    const channel = parseInt(hex.slice(start, start + 2), 16) / 255;
    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}
function contrast(first: string, second: string) {
  const [light, dark] = [luminance(first), luminance(second)].sort((a, b) => b - a);
  return (light + 0.05) / (dark + 0.05);
}

it.each(['surface', 'panel', 'elevated'])('keeps error text readable on --%s', background => {
  expect(contrast(token('danger'), token(background))).toBeGreaterThanOrEqual(4.5);
});

it('defines --danger once so no screen falls back to its own red', () => {
  expect(sheets.length).toBeGreaterThan(5);
  expect(sheets.join('\n')).not.toMatch(/var\(--danger,/);
});

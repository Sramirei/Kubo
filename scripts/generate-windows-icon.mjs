import { readFile, writeFile } from 'node:fs/promises';

// Reuse the desktop brand PNGs; never regenerate the original artwork.
const entries = await Promise.all([32, 128, 256].map(async size => ({
  size,
  png: await readFile(new URL(`../src-tauri/icons/${size}x${size}.png`, import.meta.url)),
})));
const header = Buffer.alloc(6 + entries.length * 16);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(entries.length, 4);
let offset = header.length;
entries.forEach(({ size, png }, i) => {
  const at = 6 + i * 16;
  header[at] = size % 256;
  header[at + 1] = size % 256;
  header.writeUInt16LE(1, at + 4);
  header.writeUInt16LE(32, at + 6);
  header.writeUInt32LE(png.length, at + 8);
  header.writeUInt32LE(offset, at + 12);
  offset += png.length;
});
await writeFile(new URL('../src-tauri/icons/icon.ico', import.meta.url), Buffer.concat([header, ...entries.map(e => e.png)]));

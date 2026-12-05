import { readdir, mkdir, copyFile, readFile, writeFile, unlink } from 'node:fs/promises';
import { join, basename, extname } from 'node:path';
import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';

const formats = {
  dmg: { directory: 'dmg', extension: '.dmg' },
  deb: { directory: 'deb', extension: '.deb' },
  rpm: { directory: 'rpm', extension: '.rpm' },
  AppImage: { directory: 'appimage', extension: '.AppImage' },
  nsis: { directory: 'nsis', extension: '.exe' },
};
const required = process.env.KUBO_RELEASE_FORMATS ? process.env.KUBO_RELEASE_FORMATS.split(',') : process.platform === 'darwin' ? ['dmg'] : process.platform === 'win32' ? ['nsis'] : ['deb', 'rpm', 'AppImage'];
assert.ok(required.every(f=>Object.hasOwn(formats, f)), 'Unknown release format');
const allFormats = Object.values(formats).map(f => f.extension);
const files = [];
// Only final format directories are eligible; macos/ also contains writable
// intermediate images when a packager run fails or is interrupted.
for (const format of required) {
  const { directory: folder, extension } = formats[format];
  const directory = join('src-tauri/target/release/bundle', folder);
  const entries = await readdir(directory, { withFileTypes: true });
  const installers = entries.filter(entry => entry.isFile() && /^Kubo[-_]/i.test(entry.name) && extname(entry.name) === extension && (format !== 'nsis' || entry.name.endsWith('-setup.exe')));
  assert.ok(installers.length, `Missing ${format} installer`);
  files.push(...installers.map(entry => join(directory, entry.name)));
}
await mkdir('dist-release', { recursive: true });
// dist-release is this generator's ignored output directory. Remove old generated
// installer/checksum files so reruns cannot attach an obsolete package.
for (const entry of await readdir('dist-release', { withFileTypes: true })) {
  if (entry.isFile() && (allFormats.includes(extname(entry.name)) || /^SHA256SUMS.*\.txt$/.test(entry.name))) {
    await unlink(join('dist-release', entry.name));
  }
}
const checksums = [];
for (const path of files.sort()) {
  const name = basename(path);
  assert.ok(!/[\r\n]/.test(name), 'Invalid installer name');
  await copyFile(path, join('dist-release', name));
  const digest = createHash('sha256').update(await readFile(path)).digest('hex');
  checksums.push(`${digest}  ${name}`);
}
await writeFile(`dist-release/SHA256SUMS-${process.platform}-${process.arch}.txt`, checksums.join('\n') + '\n');
console.log(`Collected ${files.length} installers for ${process.platform}/${process.arch}`);

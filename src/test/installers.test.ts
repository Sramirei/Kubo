import { mkdtemp, mkdir, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { execFileSync } from 'node:child_process';
import { expect, it } from 'vitest';

it('release collection excludes incomplete packager images and stale output', async () => {
  const fixture = await mkdtemp(join(tmpdir(), 'kubo-release-test-'));
  const formats = process.platform === 'darwin' ? ['dmg'] : ['deb', 'rpm', 'AppImage'];
  try {
    for (const format of formats) {
      const directory = join(fixture, 'src-tauri/target/release/bundle', format.toLowerCase());
      await mkdir(directory, { recursive: true });
      await writeFile(join(directory, `Kubo_0.1.0-alpha.1_test.${format}`), 'complete installer fixture');
    }
    const intermediate = join(fixture, 'src-tauri/target/release/bundle/macos');
    await mkdir(intermediate, { recursive: true });
    await writeFile(join(intermediate, `rw.123.Kubo_0.1.0-alpha.1_test.${formats[0]}`), 'incomplete');
    await mkdir(join(fixture, 'dist-release'));
    await writeFile(join(fixture, 'dist-release', `old.${formats[0]}`), 'stale');
    execFileSync(process.execPath, [resolve('scripts/collect-installers.mjs')], { cwd: fixture });
    const files = await readdir(join(fixture, 'dist-release'));
    expect(files.filter(file => !file.startsWith('SHA256SUMS'))).toEqual(
      formats.map(format => `Kubo_0.1.0-alpha.1_test.${format}`).sort(),
    );
    const checksums = await readFile(join(fixture, 'dist-release', `SHA256SUMS-${process.platform}-${process.arch}.txt`), 'utf8');
    expect(checksums).not.toMatch(/rw\.123|old\./);
    expect(checksums.trim().split('\n')).toHaveLength(formats.length);
  } finally { await rm(fixture, { recursive: true, force: true }); }
});

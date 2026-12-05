import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, mkdir, writeFile, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { createHash } from 'node:crypto';

const exec = promisify(execFile);
const script = resolve('scripts/collect-installers.mjs');

test('collects NSIS from its real bundle directory without mixing or retaining stale installers', async () => {
  const cwd = await mkdtemp(join(tmpdir(), 'kubo-windows-release-'));
  try {
    const bundle = join(cwd, 'src-tauri/target/release/bundle/nsis');
    const out = join(cwd, 'dist-release');
    await mkdir(bundle, { recursive: true });
    await mkdir(out);
    const name = 'Kubo_0.2.0-alpha.1_x64-setup.exe';
    await writeFile(join(bundle, name), 'NSIS fixture');
    await writeFile(join(bundle, 'unrelated.exe'), 'not Kubo');
    await writeFile(join(out, 'Kubo_old_x64-setup.exe'), 'obsolete');
    await writeFile(join(out, 'Kubo_old.dmg'), 'obsolete');
    await exec(process.execPath, [script], { cwd, env: { ...process.env, KUBO_RELEASE_FORMATS: 'nsis' } });
    assert.equal(await readFile(join(out, name), 'utf8'), 'NSIS fixture');
    const digest = createHash('sha256').update('NSIS fixture').digest('hex');
    const manifest = join(out, `SHA256SUMS-${process.platform}-${process.arch}.txt`);
    assert.equal(await readFile(manifest, 'utf8'), `${digest}  ${name}\n`);
    await assert.rejects(readFile(join(out, 'Kubo_old_x64-setup.exe')), { code: 'ENOENT' });
    await assert.rejects(readFile(join(out, 'Kubo_old.dmg')), { code: 'ENOENT' });
    await assert.rejects(readFile(join(out, 'unrelated.exe')), { code: 'ENOENT' });
    await rm(join(bundle, name));
    await assert.rejects(exec(process.execPath, [script], { cwd, env: { ...process.env, KUBO_RELEASE_FORMATS: 'nsis' } }), /Missing nsis installer/);
  } finally {
    await rm(cwd, { recursive: true, force: true });
  }
});

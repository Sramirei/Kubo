import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, readFile, rm, access } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { cleanupNativeSmoke } from '../native-smoke-cleanup.mjs';

test('native smoke waits for the driver to finish writing before removing its data', { skip: process.platform === 'win32' }, async () => {
  const root = await mkdtemp(join(tmpdir(), 'kubo-cleanup-test-'));
  const scratch = join(root, 'data');
  const marker = join(root, 'finished');
  const driver = spawn(process.execPath, ['--input-type=module', '-e', `
    import { mkdir, writeFile } from 'node:fs/promises';
    await mkdir(process.argv[1]);
    process.on('SIGTERM', () => setTimeout(async () => {
      await writeFile(process.argv[1] + '/last-write', 'saved');
      await writeFile(process.argv[2], 'closed');
      process.exit(0);
    }, 150));
    setInterval(() => {}, 1000);
    process.send('ready');
  `, scratch, marker], { stdio: ['ignore', 'ignore', 'inherit', 'ipc'] });
  try {
    await once(driver, 'message');
    await cleanupNativeSmoke({ driver, scratch });
    assert.equal(await readFile(marker, 'utf8'), 'closed');
    assert.equal(driver.exitCode, 0);
    await assert.rejects(access(scratch), { code: 'ENOENT' });
  } finally {
    if (driver.exitCode === null && driver.signalCode === null) {
      const closed = once(driver, 'close');
      driver.kill('SIGKILL');
      await closed;
    }
    await rm(root, { recursive: true, force: true });
  }
});

test('native smoke can clean up after a driver that already exited', async () => {
  const scratch = await mkdtemp(join(tmpdir(), 'kubo-cleanup-test-'));
  const driver = spawn(process.execPath, ['-e', 'process.exit(0)']);
  await once(driver, 'close');
  await cleanupNativeSmoke({ driver, scratch });
  await assert.rejects(access(scratch), { code: 'ENOENT' });
});

test('native smoke bounds shutdown of a driver that ignores SIGTERM', { skip: process.platform === 'win32' }, async () => {
  const scratch = await mkdtemp(join(tmpdir(), 'kubo-cleanup-test-'));
  const driver = spawn(process.execPath, ['-e', `
    process.on('SIGTERM', () => {});
    setInterval(() => {}, 1000);
    process.send('ready');
  `], { stdio: ['ignore', 'ignore', 'inherit', 'ipc'] });
  try {
    await once(driver, 'message');
    await cleanupNativeSmoke({ driver, scratch, timeoutMs: 100 });
    assert.equal(driver.signalCode, 'SIGKILL');
    await assert.rejects(access(scratch), { code: 'ENOENT' });
  } finally {
    if (driver.exitCode === null && driver.signalCode === null) {
      const closed = once(driver, 'close');
      driver.kill('SIGKILL');
      await closed;
    }
    await rm(scratch, { recursive: true, force: true });
  }
});

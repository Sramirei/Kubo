import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtemp, mkdir, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { changedFiles, evaluate } from '../check-pr-tests.mjs';

const file = (path, added = ['change'], status = 'M') => ({ path, added, status });

test('code without a test of the same area is rejected', () => {
  assert.match(evaluate({ files: [file('src/App.tsx')] })[0], /Interfaz/);
  assert.match(evaluate({ files: [file('src-tauri/src/lib.rs'), file('src/App.test.tsx')] })[0], /Núcleo/);
  assert.match(evaluate({ files: [file('scripts/verify-release.mjs')] })[0], /Scripts/);
});

test('matching tests satisfy each area, including inline Rust tests', () => {
  assert.deepEqual(evaluate({ files: [file('src/App.tsx'), file('tests/web.smoke.spec.ts')] }), []);
  assert.deepEqual(evaluate({ files: [file('src-tauri/src/domains/mod.rs'), file('src-tauri/src/domains/tests.rs')] }), []);
  assert.deepEqual(evaluate({ files: [file('src-tauri/src/projects.rs', ['    #[test]'])] }), []);
  assert.deepEqual(evaluate({ files: [file('scripts/verify-release.mjs'), file('scripts/tests/release.test.mjs')] }), []);
});

test('documentation, removals and the maintainer label need no tests', () => {
  assert.deepEqual(evaluate({ files: [file('README.md'), file('src/old.ts', [], 'D')] }), []);
  assert.deepEqual(evaluate({ files: [file('src/App.tsx')], labels: ['sin-pruebas'] }), []);
});

test('deleting or emptying a test does not count and .only is rejected', () => {
  assert.equal(evaluate({ files: [file('src/App.tsx'), file('src/App.test.tsx', [], 'D')] }).length, 1);
  assert.match(evaluate({ files: [file('src/App.test.tsx', ['it.only("x", () => {})'])] })[0], /\.only/);
});

test('titles follow conventional commits', () => {
  assert.deepEqual(evaluate({ files: [], prTitle: 'feat: add table export' }), []);
  assert.equal(evaluate({ files: [], prTitle: 'cambios varios' }).length, 1);
});

test('the diff is read from a real repository', async () => {
  const cwd = await mkdtemp(join(tmpdir(), 'kubo-pr-rules-'));
  try {
    const git = (...args) => execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid', '-c', 'commit.gpgsign=false', ...args], { cwd, encoding: 'utf8' }).trim();
    git('init', '-q');
    await writeFile(join(cwd, 'README.md'), 'base\n'); git('add', '.'); git('commit', '-qm', 'base');
    const base = git('rev-parse', 'HEAD');
    await mkdir(join(cwd, 'src')); await writeFile(join(cwd, 'src', 'a.ts'), 'export const a = 1;\n'); git('add', '.'); git('commit', '-qm', 'code');
    assert.deepEqual(changedFiles(base, 'HEAD', cwd), [{ path: 'src/a.ts', status: 'A', added: ['export const a = 1;'] }]);
  } finally { await rm(cwd, { recursive: true, force: true }); }
});

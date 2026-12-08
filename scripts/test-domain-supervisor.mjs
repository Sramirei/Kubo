// Developer smoke: real compiled entry point, disposable Apache config and owned child.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { chmod, mkdtemp, realpath, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import net from 'node:net';
import http from 'node:http';
import assert from 'node:assert/strict';
import { setTimeout as delay } from 'node:timers/promises';

if (process.platform === 'win32') throw new Error('This smoke requires macOS or Linux.');
const binary = process.env.KUBO_BINARY || resolve('src-tauri/target/debug/kubo');
const providers = [
  ['xampp-macos', '/Applications/XAMPP/xamppfiles/bin/httpd', '/Applications/XAMPP/xamppfiles/modules'],
  ['xampp-linux', '/opt/lampp/bin/httpd', '/opt/lampp/modules'],
  ['system-linux', '/usr/sbin/apache2', '/usr/lib/apache2/modules'],
  ['system-fedora', '/usr/sbin/httpd', '/usr/lib64/httpd/modules'],
];
const provider = providers.find(([, apache]) => existsSync(apache));
if (!provider) throw new Error('An existing compatible Apache/mod_php installation is required.');
const [providerId, apache, modules] = provider;
const folder = await realpath(await mkdtemp(join(tmpdir(), 'kubo-supervisor-smoke-')));
await chmod(folder, 0o700);
assert(!/[\r\n"${}|]/.test(folder), 'Unsafe temporary path for Apache configuration.');
const foreign = net.createServer(socket => socket.end());
let child;
let exited;
let output = '';
const alive = () => child && child.exitCode === null && child.signalCode === null;
const cleanup = () => { if (alive()) { try { process.kill(-child.pid, 'SIGKILL'); } catch { /* Already gone. */ } } };
process.once('SIGINT', cleanup);
process.once('SIGTERM', cleanup);
try {
  await new Promise((res, rej) => { foreign.once('error', rej); foreign.listen(0, '127.0.0.1', res); });
  const reservation = net.createServer();
  await new Promise((res, rej) => { reservation.once('error', rej); reservation.listen(0, '127.0.0.1', res); });
  const port = reservation.address().port;
  await new Promise(res => reservation.close(res));
  const compiled = spawnSync(apache, ['-l'], { encoding: 'utf8', timeout: 5000 });
  assert.equal(compiled.status, 0, compiled.stderr);
  let config = `ServerRoot "${folder}"\nDefaultRuntimeDir "${folder}"\nPidFile "${folder}/httpd.pid"\nListen 127.0.0.1:${port}\nServerName kubo-fixture.localhost\nErrorLog "${folder}/error.log"\n`;
  for (const [name, staticName] of [['mpm_prefork', 'prefork.c'], ['unixd', 'unixd.c'], ['authz_core', 'mod_authz_core.c'], ['authz_host', 'mod_authz_host.c'], ['dir', 'mod_dir.c']]) {
    if (!compiled.stdout.split('\n').some(line => [staticName, `mod_${name}.c`].includes(line.trim()))) {
      config += `LoadModule ${name}_module "${join(modules, `mod_${name}.so`)}"\n`;
    }
  }
  config += `DocumentRoot "${folder}"\nDirectoryIndex index.html\n<Directory "${folder}">\nRequire local\nOptions -Indexes\n</Directory>\n`;
  await writeFile(join(folder, 'httpd.conf'), config, { mode: 0o600 });
  await writeFile(join(folder, 'index.html'), 'KUBO_COMPILED_SUPERVISOR_FIXTURE', { mode: 0o600 });
  child = spawn(binary, ['--kubo-domain-supervisor'], {
    detached: true, stdio: ['pipe', 'pipe', 'pipe'], env: { PATH: '/usr/bin:/bin:/usr/sbin:/sbin', LC_ALL: 'C' },
  });
  exited = new Promise(res => { child.once('error', error => { output += error.message; res({ error }); }); child.once('exit', (code, signal) => res({ code, signal })); });
  child.stdin.on('error', () => {});
  for (const stream of [child.stdout, child.stderr]) stream.on('data', bytes => { output = (output + bytes).slice(-32768); });
  // Esta configuración sirve HTML estático: el protocolo exige elegir PHP explícitamente.
  child.stdin.write(`${JSON.stringify({ provider_id: providerId, folder, php: false })}\n`);
  const read = () => new Promise(res => {
    const request = http.get({ host: '127.0.0.1', port, headers: { Host: `kubo-fixture.localhost:${port}` } }, response => {
      let body = ''; response.on('data', bytes => { body += bytes; }); response.on('end', () => res(response.statusCode === 200 && body === 'KUBO_COMPILED_SUPERVISOR_FIXTURE'));
    });
    request.setTimeout(500, () => request.destroy()); request.on('error', () => res(false));
  });
  let ready = false;
  for (let i = 0; i < 100 && alive(); i++) { if (await read()) { ready = true; break; } await delay(100); }
  assert(ready, output);
  child.stdin.end(); // Same EOF the OS delivers when Kubo is killed.
  const stopped = await Promise.race([exited, delay(6000, null, { ref: false })]);
  assert(stopped, 'The compiled supervisor did not stop after ownership EOF.');
  assert.equal(stopped.signal, 'SIGKILL', output); // Anchored final group teardown.
  assert.equal(await read(), false, 'Apache survived its supervisor.');
  assert(foreign.listening, 'Foreign listener was affected.');
  const foreignConnected = await new Promise(res => {
    const socket = net.connect(foreign.address().port, '127.0.0.1');
    socket.once('connect', () => { socket.destroy(); res(true); }); socket.once('error', () => res(false));
  });
  assert(foreignConnected);
  console.log('Compiled supervisor: real HTTP, ownership EOF, Apache teardown and foreign listener preservation passed.');
} finally {
  cleanup();
  if (exited) await exited.catch(() => {});
  await new Promise(res => foreign.close(res));
  await rm(folder, { recursive: true, force: true });
  process.off('SIGINT', cleanup); process.off('SIGTERM', cleanup);
}

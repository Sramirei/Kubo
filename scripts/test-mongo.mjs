// Runs only against a mongod child owned by this script. No software is installed.
import { spawn } from 'node:child_process';
import { access, mkdtemp, rm } from 'node:fs/promises';
import { constants } from 'node:fs';
import net from 'node:net';
import { tmpdir, homedir } from 'node:os';
import { isAbsolute, join } from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as delay } from 'node:timers/promises';

const binary = process.env.KUBO_MONGO_BIN;
if (!binary || !isAbsolute(binary)) throw new Error('Set KUBO_MONGO_BIN to the absolute path of a verified or already installed mongod.');
await access(binary, constants.X_OK);
const directory = await mkdtemp(join(tmpdir(), 'kubo-mongo-test-'));
let server;
let serverExit;
let tests;
let signal;
function terminate(name) {
  signal = name;
  tests?.kill('SIGTERM');
  server?.kill('SIGTERM');
}
const interrupt = () => terminate('SIGINT');
const stop = () => terminate('SIGTERM');
process.once('SIGINT', interrupt);
process.once('SIGTERM', stop);

function waitForExit(child) {
  return new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('exit', (code, sig) => resolve({ code, sig }));
  });
}

async function localPort() {
  const reservation = net.createServer();
  await new Promise((resolve, reject) => {
    reservation.once('error', reject);
    reservation.listen(0, '127.0.0.1', resolve);
  });
  const { port } = reservation.address();
  await new Promise(resolve => reservation.close(resolve));
  return port;
}

try {
  const port = await localPort();
  if (signal) throw new Error('Temporary MongoDB fixture interrupted.');
  server = spawn(binary, ['--bind_ip', '127.0.0.1', '--port', String(port), '--dbpath', directory, '--nounixsocket', '--auth'],
    { stdio: ['ignore', 'pipe', 'ignore'] });
  serverExit = waitForExit(server);
  const lines = createInterface({ input: server.stdout });
  const ready = new Promise(resolve => lines.on('line', line => {
    try {
      const entry = JSON.parse(line);
      if (entry.msg === 'Waiting for connections' && entry.attr?.port === port) resolve(true);
    } catch {
      // Only structured messages from this child can mark its listener ready.
    }
  }));
  const started = await Promise.race([ready, serverExit.then(() => false), delay(20000, false, { ref: false })]);
  if (!started || signal) throw new Error('The temporary MongoDB child did not reach its owned loopback listener.');
  const cargo = process.env.KUBO_CARGO || join(homedir(), '.cargo', 'bin', 'cargo');
  tests = spawn(cargo, ['test', '--locked', '--manifest-path', 'src-tauri/Cargo.toml', 'mongo_workspace_roundtrip', '--', '--ignored', '--nocapture'],
    {
      stdio: 'inherit',
      env: { ...process.env, KUBO_TEST_MONGO_ISOLATED: '1', KUBO_TEST_MONGO_PORT: String(port) },
    });
  const result = await waitForExit(tests);
  process.exitCode = result.code ?? 1;
} finally {
  try {
    if (server && serverExit) {
      server.kill('SIGTERM');
      const done = await Promise.race([serverExit, delay(8000, null, { ref: false })]);
      if (done === null) {
        server.kill('SIGKILL');
        await serverExit;
      }
    }
  } finally {
    process.off('SIGINT', interrupt);
    process.off('SIGTERM', stop);
    await rm(directory, { recursive: true, force: true });
  }
}

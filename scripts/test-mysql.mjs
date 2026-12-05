// Runs only against a new, temporary MariaDB data directory and a random loopback port.
import { randomBytes } from 'node:crypto';
import { spawn, spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { mkdir, mkdtemp, rm } from 'node:fs/promises';
import { homedir, tmpdir, userInfo } from 'node:os';
import { join } from 'node:path';
import { createServer } from 'node:net';
import { setTimeout as delay } from 'node:timers/promises';

const defaultBase = process.platform === 'darwin' ? '/Applications/XAMPP/xamppfiles' : '/usr';
const base = process.env.KUBO_MARIADB_BASE || defaultBase;
const pick = (...names) => names.map((name) => join(base, name)).find(existsSync);
const installer = pick('bin/mariadb-install-db', 'bin/mysql_install_db');
const server = pick('sbin/mariadbd', 'sbin/mysqld', 'bin/mariadbd');
const client = pick('bin/mariadb', 'bin/mysql');
if (!installer || !server || !client) {
  throw new Error('Indica una instalación existente con KUBO_MARIADB_BASE.');
}

const directory = await mkdtemp(join(tmpdir(), 'kubo-ma-'));
const data = join(directory, 'data');
const work = join(directory, 'tmp');
const socket = join(directory, 'mysql.sock');
const lease = createServer();
let database;
let test;
const terminate = () => {
  test?.kill('SIGTERM');
  database?.kill('SIGTERM');
};
process.once('SIGINT', terminate);
process.once('SIGTERM', terminate);
try {
  await mkdir(data, { mode: 0o700 });
  await mkdir(work, { mode: 0o700 });
  const install = spawnSync(installer, [
    '--no-defaults', `--basedir=${base}`, `--datadir=${data}`,
    '--force', '--skip-test-db', '--auth-root-authentication-method=socket',
    `--auth-root-socket-user=${userInfo().username}`,
  ], { encoding: 'utf8', env: { ...process.env, TMPDIR: work }, timeout: 90000 });
  if (install.status !== 0) throw new Error(`MariaDB no pudo inicializar su data temporal. ${install.stderr ?? ''}`);

  await new Promise((resolve, reject) => { lease.once('error', reject); lease.listen(0, '127.0.0.1', resolve); });
  const port = lease.address().port;
  await new Promise((resolve) => lease.close(resolve));
  database = spawn(server, [
    '--no-defaults', `--basedir=${base}`, `--datadir=${data}`, `--tmpdir=${work}`,
    `--socket=${socket}`, `--pid-file=${join(directory, 'mysql.pid')}`,
    `--log-error=${join(directory, 'mysql.log')}`, '--bind-address=127.0.0.1', `--port=${port}`,
    '--skip-name-resolve', '--local-infile=0', '--event-scheduler=ON',
  ], { stdio: 'ignore' });
  let spawnFailed = false;
  database.on('error', () => { spawnFailed = true; });
  const socketArgs = ['--no-defaults', '--protocol=SOCKET', `--socket=${socket}`, `--user=${userInfo().username}`, '--batch'];
  let ready = false;
  for (let i = 0; i < 100 && database.exitCode === null && !spawnFailed; i += 1) {
    if (existsSync(socket) && spawnSync(client, socketArgs, { input: 'SELECT 1;', stdio: ['pipe', 'ignore', 'ignore'], timeout: 2000 }).status === 0) {
      ready = true;
      break;
    }
    await delay(100);
  }
  if (!ready) throw new Error('La instancia temporal de MariaDB no respondió en su socket privado.');

  const password = randomBytes(24).toString('hex');
  const adminPassword = randomBytes(24).toString('hex');
  const setup = spawnSync(client, socketArgs, {
    input: `CREATE DATABASE kubo_qa CHARACTER SET utf8mb4;
      CREATE USER 'kuboqa'@'127.0.0.1' IDENTIFIED BY '${password}';
      GRANT ALL ON \`kubo\\_%\`.* TO 'kuboqa'@'127.0.0.1';
      CREATE USER 'kuboadmin'@'127.0.0.1' IDENTIFIED BY '${adminPassword}';
      GRANT ALL ON *.* TO 'kuboadmin'@'127.0.0.1' WITH GRANT OPTION;
      CREATE DATABASE kubo_vendor_src CHARACTER SET utf8mb4;
      USE kubo_vendor_src;
      CREATE TABLE t (id INT PRIMARY KEY, note TEXT, data BLOB);
      INSERT INTO t VALUES (1, 'it''s; ñ', 0x00ff275c0a3b);
      CREATE VIEW v AS SELECT id FROM t;
      DELIMITER $$
      CREATE TRIGGER t_bi BEFORE INSERT ON t FOR EACH ROW BEGIN SET NEW.note = COALESCE(NEW.note, ';'); END$$
      DELIMITER ;`,
    stdio: ['pipe', 'ignore', 'ignore'], timeout: 4000,
  });
  if (setup.status !== 0) throw new Error('No se pudo crear el usuario de QA en la instancia temporal.');

  const vendorDump = join(directory, 'vendor.sql');
  const dumper = pick('bin/mariadb-dump', 'bin/mysqldump');
  if (dumper) {
    const dumped = spawnSync(dumper, ['--no-defaults', '--protocol=SOCKET', `--socket=${socket}`,
      `--user=${userInfo().username}`, '--routines', '--triggers', `--result-file=${vendorDump}`, 'kubo_vendor_src'], { timeout: 20000 });
    if (dumped.status !== 0) throw new Error('No se pudo generar el volcado de referencia.');
  }

  const cargo = join(homedir(), '.cargo', 'bin', 'cargo');
  const args = ['test', '--locked', '--manifest-path', 'src-tauri/Cargo.toml', 'mysql_mariadb', '--', '--ignored', '--nocapture', '--test-threads=1'];
  test = spawn(existsSync(cargo) ? cargo : 'cargo', args, {
    stdio: 'inherit',
    env: {
      ...process.env, KUBO_TEST_MARIADB_ISOLATED: '1', KUBO_TEST_MARIADB_PORT: String(port),
      KUBO_TEST_MARIADB_SECRET: password, KUBO_TEST_MARIADB_ADMIN_SECRET: adminPassword,
      ...(dumper ? { KUBO_TEST_MARIADB_DUMP: vendorDump } : {}),
    },
  });
  process.exitCode = await new Promise((resolve, reject) => {
    test.once('exit', (code) => resolve(code ?? 1));
    test.once('error', reject);
  });
} finally {
  if (database && database.exitCode === null && !database.signalCode) {
    const stopped = new Promise((resolve) => database.once('close', resolve));
    database.kill('SIGTERM');
    const force = setTimeout(() => database.kill('SIGKILL'), 8000);
    try { await stopped; } finally { clearTimeout(force); }
  }
  process.off('SIGINT', terminate);
  process.off('SIGTERM', terminate);
  await rm(directory, { recursive: true, force: true });
}

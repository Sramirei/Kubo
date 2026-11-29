// Deletes only reproducible Rust artifacts belonging to this checkout.
import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
const root = resolve(fileURLToPath(new URL('..', import.meta.url)));
const candidate = join(process.env.CARGO_HOME || join(homedir(), '.cargo'), 'bin', 'cargo');
const cargo = existsSync(candidate) ? candidate : 'cargo';
const target = join(root, 'src-tauri', 'target');
console.log(`Limpiando solo artefactos regenerables: ${target}`);
console.log('Se conservan código, recursos, dependencias descargadas e instaladores de dist-release.');
const child = spawn(cargo, ['clean', '--manifest-path', join(root, 'src-tauri', 'Cargo.toml'), '--target-dir', target], { stdio: 'inherit' });
child.once('error', error => { console.error(error.message); process.exitCode = 1; });
child.once('exit', code => { process.exitCode = code ?? 1; });

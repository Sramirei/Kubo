import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { delimiter, join } from 'node:path';
import { run } from '@tauri-apps/cli';

// Make rustup available only to this command; leave shell profiles untouched.
const cargoBin = join(process.env.CARGO_HOME || join(homedir(), '.cargo'), 'bin');
if (existsSync(join(cargoBin, process.platform === 'win32' ? 'cargo.exe' : 'cargo'))) {
  process.env.PATH = `${cargoBin}${delimiter}${process.env.PATH || ''}`;
}
try {
  await run(process.argv.slice(2), 'Kubo');
} catch (error) {
  console.error(error instanceof Error ? error.message : error);
  process.exitCode = 1;
}

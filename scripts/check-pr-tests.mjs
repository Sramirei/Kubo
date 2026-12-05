// Pull request rules: production code needs a test change of the same kind.
import { execFileSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';

export const EXCEPTION_LABEL = 'sin-pruebas';
const title = /^(feat|fix|docs|test|refactor|perf|build|ci|chore|revert)(\([a-z0-9-]+\))?!?: .{8,}$/;

const areas = [
  {
    name: 'Interfaz (src/)',
    code: path => /^src\/.+\.(ts|tsx)$/.test(path) && !/\.test\.tsx?$|^src\/test\/|\.d\.ts$/.test(path),
    test: file => /^src\/.+\.test\.tsx?$|^tests\/.+\.ts$/.test(file.path),
    hint: 'agrega o ajusta un *.test.tsx junto al componente, o un caso en tests/',
  },
  {
    name: 'Núcleo (src-tauri/)',
    code: path => /^src-tauri\/src\/.+\.rs$/.test(path) && !/(^|\/)tests?(\.rs|\/)/.test(path),
    test: file => /^src-tauri\/(src\/(.+\/)?tests?(\.rs|\/.+\.rs)|tests\/.+\.rs)$/.test(file.path)
      || (file.path.endsWith('.rs') && file.added.some(line => /#\[(tokio::)?test\b/.test(line))),
    hint: 'agrega un #[test] o actualiza el tests.rs del módulo',
  },
  {
    name: 'Scripts (scripts/)',
    code: path => /^scripts\/[^/]+\.(mjs|ps1)$/.test(path) && !/^scripts\/(test-|.*smoke)/.test(path),
    test: file => /^scripts\/(tests\/.+\.mjs|test-[^/]+\.mjs|[^/]*smoke[^/]*)$/.test(file.path),
    hint: 'agrega un caso en scripts/tests/',
  },
];

/** files: [{ path, status, added: string[] }] where status is the git letter. */
export function evaluate({ files, labels = [], prTitle }) {
  const errors = [];
  const present = files.filter(file => file.status !== 'D');
  if (prTitle !== undefined && !title.test(prTitle))
    errors.push('El título debe seguir Conventional Commits, por ejemplo "feat: add table export".');
  for (const file of present) {
    if (/\.(test|spec)\.tsx?$/.test(file.path) && file.added.some(line => /\b(it|test|describe)\.only\s*\(/.test(line)))
      errors.push(`${file.path} deja una prueba con .only; el resto de la suite no se ejecutaría.`);
  }
  if (!labels.includes(EXCEPTION_LABEL)) {
    for (const area of areas) {
      const code = present.filter(file => area.code(file.path) && file.added.length);
      if (code.length && !present.some(file => area.test(file) && file.added.length))
        errors.push(`${area.name}: cambió ${code.map(file => file.path).slice(0, 5).join(', ')} sin pruebas; ${area.hint}.`);
    }
  }
  return errors;
}

export function changedFiles(base, head, cwd = process.cwd()) {
  const git = args => execFileSync('git', ['-c', 'core.quotePath=false', ...args], { cwd, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  const range = `${base}...${head}`;
  return git(['diff', '--no-renames', '--name-status', range]).split('\n').filter(Boolean).map(row => {
    const [status, path] = row.split('\t');
    const added = status === 'D' ? [] : git(['diff', '--no-renames', '--unified=0', range, '--', path])
      .split('\n').filter(line => line.startsWith('+') && !line.startsWith('+++')).map(line => line.slice(1)).filter(line => line.trim());
    return { path, status, added };
  });
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const base = process.env.BASE_SHA ?? process.argv[2] ?? 'origin/main';
  const head = process.env.HEAD_SHA ?? 'HEAD';
  const errors = evaluate({
    files: changedFiles(base, head),
    labels: JSON.parse(process.env.PR_LABELS || '[]'),
    prTitle: process.env.PR_TITLE,
  });
  if (errors.length) {
    console.error(errors.map(error => `✗ ${error}`).join('\n'));
    console.error(`Si el cambio no puede probarse, explica por qué en el PR; un mantenedor decide si aplica la etiqueta "${EXCEPTION_LABEL}".`);
    process.exit(1);
  }
  console.log('✓ El PR cumple las reglas de pruebas.');
}

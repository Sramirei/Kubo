import { useState } from 'react';
import { Modal } from '../Controls';
import type { SqliteCell, SqliteColumn } from './client';

export function formatCell(cell: SqliteCell): string {
  switch (cell.kind) {
    case 'null': return 'NULL';
    case 'text': return cell.value === '' ? 'Texto vacío' : cell.value;
    case 'blob': return `BLOB · ${cell.value.length / 2} bytes · 0x${cell.value}`;
    case 'textBytes': return `Texto en bytes · 0x${cell.value}`;
    default: return cell.value;
  }
}

export function CellPreview({ cell, column, row }: { cell: SqliteCell; column: string; row: number }) {
  const [expanded, setExpanded] = useState(false);
  const value = formatCell(cell);
  const special = cell.kind === 'null' || (cell.kind === 'text' && cell.value === '');
  const inspect = value.length > 110 || cell.kind === 'blob' || cell.kind === 'textBytes';
  if (!inspect) return <span className={special ? 'db-null' : undefined}>{value}</span>;
  return <>
    <button type="button" className="sqlite-cell-preview" aria-label={`Ver ${column}, fila ${row}`} onClick={() => setExpanded(true)}>
      {value.length > 110 ? `${value.slice(0, 110)}…` : value}
    </button>
    {expanded && <Modal title={column} onClose={() => setExpanded(false)}>
      <pre className="sqlite-value" tabIndex={0}>{value}</pre>
    </Modal>}
  </>;
}

interface Draft {
  kind: SqliteCell['kind'] | 'default';
  value: string;
}

const kinds: { value: Draft['kind']; label: string }[] = [
  { value: 'default', label: 'Valor predeterminado' },
  { value: 'null', label: 'NULL' },
  { value: 'integer', label: 'Entero de 64 bits' },
  { value: 'real', label: 'Real' },
  { value: 'text', label: 'Texto' },
  { value: 'blob', label: 'BLOB hexadecimal' },
  { value: 'textBytes', label: 'Texto en bytes hexadecimales' },
];

function toDraft(cell: SqliteCell | undefined): Draft {
  return cell
    ? { kind: cell.kind, value: cell.kind === 'null' ? '' : cell.value }
    : { kind: 'default', value: '' };
}

export function RecordDialog({ mode, columns, row, onClose, onSave, busy, error }: {
  mode: 'insert' | 'update' | 'duplicate';
  columns: SqliteColumn[];
  row?: SqliteCell[];
  onClose(): void;
  onSave(values: Record<string, SqliteCell>): void;
  busy: boolean;
  error: string;
}) {
  const editing = mode === 'update';
  const fields = columns.flatMap((column, index) => column.hidden === 0 ? [{ column, original: toDraft(row?.[index]) }] : []);
  const [drafts, setDrafts] = useState(() => fields.map(field => field.original));
  const [validation, setValidation] = useState('');
  function change(index: number, draft: Draft) {
    setValidation('');
    setDrafts(previous => previous.map((current, position) => position === index ? draft : current));
  }
  const changed = !editing || drafts.some((draft, index) => draft.kind !== fields[index].original.kind || draft.value !== fields[index].original.value);
  function submit() {
    const values: [string, SqliteCell][] = [];
    for (const [index, draft] of drafts.entries()) {
      const { column, original } = fields[index];
      if (draft.kind === 'default' || (editing && draft.kind === original.kind && draft.value === original.value)) continue;
      const value = draft.kind === 'text' ? draft.value : draft.value.trim();
      if (draft.kind === 'integer' && (!/^[+-]?\d+$/.test(value) || BigInt(value) < -(2n ** 63n) || BigInt(value) >= 2n ** 63n)) {
        setValidation(`${column.name} requiere un entero de 64 bits.`);
        return;
      }
      if (draft.kind === 'real' && !/^(?:[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:e[+-]?\d+)?|[+-]?inf(?:inity)?)$/i.test(value)) {
        setValidation(`${column.name} requiere un número real.`);
        return;
      }
      if ((draft.kind === 'blob' || draft.kind === 'textBytes') && !/^(?:[\da-f]{2})*$/i.test(value)) {
        setValidation(`${column.name} requiere pares de dígitos hexadecimales.`);
        return;
      }
      values.push([column.name, draft.kind === 'null' ? { kind: 'null' } : { kind: draft.kind, value }]);
    }
    onSave(Object.fromEntries(values));
  }
  return <Modal title={editing ? 'Editar registro' : mode === 'duplicate' ? 'Duplicar registro' : 'Nuevo registro'} onClose={onClose} busy={busy}>
    {mode === 'duplicate' && <p className="db-help">Ajusta la clave primaria o elige un valor predeterminado antes de guardar la copia.</p>}
    <form onSubmit={event => { event.preventDefault(); submit(); }}>
      <div className="sqlite-record-fields">
        {fields.map(({ column }, index) => {
          const draft = drafts[index];
          return <fieldset key={column.name}>
            <legend>{column.name}</legend>
            <small>{column.declaredType || 'Sin tipo declarado'}{column.primaryKeyOrder > 0 && ' · Clave primaria'}{column.notNull && ' · NOT NULL'}</small>
            {column.defaultSql !== null && <small>Predeterminado: {column.defaultSql}</small>}
            <label>Tipo de {column.name}
              <select value={draft.kind} disabled={busy} onChange={event => change(index, { kind: event.target.value as Draft['kind'], value: draft.value })}>
                {kinds.filter(kind => !editing || kind.value !== 'default').map(kind => <option key={kind.value} value={kind.value}>{kind.label}</option>)}
              </select>
            </label>
            {draft.kind !== 'default' && draft.kind !== 'null' && <label>Valor de {column.name}
              <textarea value={draft.value} rows={2} disabled={busy}
                onChange={event => change(index, { ...draft, value: event.target.value })} />
            </label>}
          </fieldset>;
        })}
      </div>
      {(validation || error) && <p className="db-error" role="alert">{validation || error}</p>}
      <div className="db-form-actions">
        <button type="button" disabled={busy} onClick={onClose}>Cancelar</button>
        <button type="submit" className="db-primary" disabled={busy || !changed}>Guardar registro</button>
      </div>
    </form>
  </Modal>;
}

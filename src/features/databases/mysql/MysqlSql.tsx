import { useEffect, useRef, useState } from 'react';
import { Play, Square } from 'lucide-react';
import { errorMessage } from '../client';
import { Action } from '../Controls';
import { QueryLibrary, recordExecution } from '../QueryLibrary';
import { SqlHighlight } from '../SqlHighlight';
import { ConfirmationDialog } from '../ConfirmationDialog';
import { cellText } from './client';
import type { MysqlClient, MysqlConnection, MysqlQueryOutcome } from './client';

interface SqlResult {
  outcome: MysqlQueryOutcome;
  tab: number;
}

let nextOperation = 0;

export interface SqlActivity {
  operationId: string | null;
  dirty: boolean;
}

export function MysqlSql({ client, connection, database, onChanged, onActivity }: {
  client: MysqlClient; connection: MysqlConnection; database: string | null; onChanged(): void;
  onActivity(activity: SqlActivity): void;
}) {
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [results, setResults] = useState<Record<string, SqlResult>>({});
  const [busy, setBusy] = useState<{ operationId: string; key: string } | null>(null);
  const [error, setError] = useState<{ key: string; message: string } | null>(null);
  const [seconds, setSeconds] = useState(30);
  const [favorite, setFavorite] = useState<string | null>(null);
  const editor = useRef<HTMLTextAreaElement>(null);
  const highlight = useRef<HTMLPreElement>(null);
  const running = useRef<string | null>(null);
  const key = JSON.stringify(database);
  const sql = drafts[key] ?? '';
  const result = results[key];
  const selected = result?.outcome.results[result.tab];
  const destination = `${connection.name} · ${database ?? 'sin base predeterminada'}`;
  const validTimeout = Number.isInteger(seconds) && seconds >= 1 && seconds <= 120;
  const dirty = Object.values(drafts).some((draft) => draft.trim());
  const operationId = busy?.operationId ?? null;

  useEffect(() => {
    onActivity({ operationId, dirty });
  }, [operationId, dirty, onActivity]);

  function changeDraft(draft: string) {
    setDrafts((previous) => ({ ...previous, [key]: draft }));
  }

  async function run() {
    if (running.current || !sql.trim() || !validTimeout) return;
    const operationId = `${Date.now()}-${++nextOperation}`;
    const selection = editor.current?.value.slice(editor.current.selectionStart, editor.current.selectionEnd);
    running.current = operationId;
    setBusy({ operationId, key });
    setError(null);
    setResults((previous) => {
      const copy = { ...previous };
      delete copy[key];
      return copy;
    });
    try {
      const outcome = await client.execute({
        connectionId: connection.id, database, operationId,
        sql: selection?.trim() ? selection : sql, timeoutSeconds: seconds,
      });
      setResults((previous) => ({ ...previous, [key]: { outcome, tab: 0 } }));
      void recordExecution('mysql', outcome.elapsedMs, outcome.status === 'completed', outcome.results.length).catch(() => undefined);
      onChanged();
    } catch (failure) {
      setError({ key, message: errorMessage(failure) });
    } finally {
      setBusy(null);
      running.current = null;
    }
  }

  async function cancel() {
    if (!busy) return;
    try {
      await client.cancel(connection.id, busy.operationId);
    } catch (failure) {
      setError({ key: busy.key, message: errorMessage(failure) });
    }
  }

  return <section className="db-sql" aria-label="Editor SQL MySQL y MariaDB">
    <div className="db-operation-bar">
      <Action tip="Ejecutar la selección o el contenido" disabled={!!busy || !sql.trim() || !validTimeout} onClick={() => void run()}><Play size={14} />Ejecutar SQL</Action>
      <Action tip="Detener la ejecución activa de esta conexión" disabled={!busy} onClick={() => void cancel()}><Square size={13} />Cancelar consulta</Action>
      <label>Tiempo máximo <input aria-label="Tiempo máximo de consulta" type="number" min={1} max={120} value={seconds} disabled={!!busy} onChange={(event) => setSeconds(Number(event.target.value))} /> s</label>
    </div>
    <div className="db-sql-input">
      <label htmlFor={`mysql-sql-${connection.id}`}>Consulta SQL</label>
      <div className="db-code">
        <pre ref={highlight} aria-hidden="true"><SqlHighlight sql={sql} /></pre>
        <textarea id={`mysql-sql-${connection.id}`} ref={editor} value={sql} spellCheck={false} maxLength={262144}
          disabled={busy?.key === key}
          onChange={(event) => changeDraft(event.target.value)}
          onScroll={(event) => {
            if (highlight.current) {
              highlight.current.scrollTop = event.currentTarget.scrollTop;
              highlight.current.scrollLeft = event.currentTarget.scrollLeft;
            }
          }}
          onKeyDown={(event) => {
            if ((event.metaKey || event.ctrlKey) && event.key === 'Enter') {
              event.preventDefault();
              void run();
            }
          }} />
      </div>
    </div>
    <p className="db-help">Destino: {destination}. Cada ejecución abre una sesión propia. Envía BEGIN y COMMIT en el mismo script. El DDL puede confirmar cambios de forma implícita. ⌘/Ctrl+Enter ejecuta.</p>
    <QueryLibrary engine="mysql" query={sql} onUse={(value) => sql.trim() && sql !== value ? setFavorite(value) : changeDraft(value)} blocked={!!busy} />
    {favorite !== null && <ConfirmationDialog value={{
      message: `Reemplazar el borrador SQL de ${destination} con la consulta favorita.`,
      resolve: (accepted) => { if (accepted) changeDraft(favorite); },
    }} onClose={() => setFavorite(null)} />}
    {busy && <p className="db-help" role="status">Ejecutando consulta…</p>}
    {error?.key === key && <p className="db-error" role="alert">{error.message}</p>}
    {result && <>
      <div className="db-result-heading">
        <span>{result.outcome.elapsedMs} ms</span>
        {selected && <span>{selected.columns.length ? `${selected.rows.length} filas mostradas` : `${selected.affectedRows} filas afectadas`}</span>}
        {result.outcome.truncated && <strong>Resultados limitados</strong>}
      </div>
      {result.outcome.error && <p className="db-error" role="alert">{result.outcome.error}</p>}
      <div className="db-result-tabs" aria-label="Conjuntos de resultados">
        {result.outcome.results.map((_, index) => <button key={index} type="button" aria-pressed={result.tab === index}
          onClick={() => setResults((previous) => ({ ...previous, [key]: { ...result, tab: index } }))}>Resultado {index + 1}</button>)}
      </div>
      {!!selected?.columns.length && <div className="db-table-scroll" tabIndex={0} aria-label="Resultados SQL">
        <table className="db-table">
          <thead><tr>{selected.columns.map((column, index) => <th key={index} scope="col">{column}</th>)}</tr></thead>
          <tbody>{selected.rows.map((row, index) => <tr key={index}>{row.map((cell, cellIndex) =>
            <td key={cellIndex} className={cell.kind === 'null' ? 'db-null' : undefined} title={cellText(cell)}>{cellText(cell)}</td>)}</tr>)}</tbody>
        </table>
        {!selected.rows.length && <p className="db-empty">Sin filas.</p>}
      </div>}
    </>}
  </section>;
}

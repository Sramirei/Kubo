import { useEffect, useState } from 'react';
import { Action, Modal } from '../Controls';
import { ConfirmationDialog } from '../ConfirmationDialog';
import { errorMessage } from '../client';
import { cellText, generated, valueKind } from './client';
import type { MysqlCell, MysqlClient, MysqlColumn, MysqlConnection, MysqlMutation, MysqlPage, MysqlRead, MysqlStructure, MysqlTable } from './client';
import { MysqlDdlDialog } from './MysqlOperations';
import { MysqlTransferProgress, useMysqlTransfer } from './MysqlTransfer';

type Fields = Record<string, MysqlCell>;
type Mode = 'omit' | 'value' | 'null';
type RecordMode = 'new' | 'duplicate' | 'edit';

function RecordDialog({ columns, mode, original, title, save, close }: {
  columns: MysqlColumn[]; mode: RecordMode; original: Fields; title: string;
  save(action: MysqlMutation): Promise<void>; close(): void;
}) {
  const writable = columns.filter((column) => !generated(column));
  const [draft, setDraft] = useState<Record<string, {mode: Mode; value: string}>>(() => Object.fromEntries(writable.map((column) => {
    const previous = original[column.name];
    const copy = mode === 'duplicate' && !column.extra.includes('auto_increment');
    return [column.name, {
      mode: copy ? (previous?.kind === 'null' ? 'null' : 'value') : 'omit',
      value: previous && previous.kind !== 'null' ? previous.value : '',
    }];
  })));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  return <Modal title={title} busy={busy} onClose={close}>
    <form onSubmit={async (event) => {
      event.preventDefault();
      if (busy) return;
      setBusy(true);
      setError('');
      const values: Fields = Object.fromEntries(writable.flatMap((column) => {
        const field = draft[column.name];
        if (field.mode === 'omit') return [];
        return [[column.name, field.mode === 'null' ? { kind: 'null' } : { kind: valueKind(column), value: field.value }]];
      }));
      try {
        await save(mode === 'edit' ? { kind: 'update', values, original } : { kind: 'insert', values });
      } catch (failure) {
        setError(errorMessage(failure));
      } finally {
        setBusy(false);
      }
    }}>
      <div className="mysql-record-fields">
        {writable.map((column) => {
          const field = draft[column.name];
          const change = (patch: Partial<typeof field>) => setDraft((previous) => ({
            ...previous, [column.name]: { ...previous[column.name], ...patch },
          }));
          return <fieldset key={column.name}>
            <legend>{column.name} <small>{column.columnType}</small></legend>
            <label>Modo de {column.name} <select value={field.mode} disabled={busy} onChange={(event) => change({ mode: event.target.value as Mode })}>
              <option value="omit">{mode === 'edit' ? 'Conservar actual' : 'Usar el valor predeterminado'}</option>
              <option value="value">Asignar valor</option>
              {column.nullable && <option value="null">Asignar NULL</option>}
            </select></label>
            {field.mode === 'value' && <label>Valor de {column.name}{valueKind(column) === 'binary' && ' (hexadecimal)'}
              <textarea value={field.value} disabled={busy} rows={2} maxLength={65536}
                onChange={(event) => change({ value: event.target.value })} />
            </label>}
          </fieldset>;
        })}
      </div>
      {error && <p className="db-error" role="alert">{error}</p>}
      <div className="db-form-actions">
        <button type="button" disabled={busy} onClick={close}>Cancelar</button>
        <button className="db-primary" disabled={busy || mode === 'edit' && Object.values(draft).every((field) => field.mode === 'omit')}>
          {busy ? 'Guardando…' : 'Guardar registro'}
        </button>
      </div>
    </form>
  </Modal>;
}

function StructureView({ structure }: {structure: MysqlStructure}) {
  return <>
    <section className="mysql-structure" aria-label="Columnas">
      <h3>Columnas</h3>
      <div className="db-table-scroll" tabIndex={0} aria-label="Definición de columnas"><table className="db-table">
        <thead><tr><th>Columna</th><th>Tipo</th><th>NULL</th><th>Predeterminado</th><th>Opciones</th></tr></thead>
        <tbody>{structure.columns.map((column) => <tr key={column.name}>
          <th scope="row">{column.name}</th><td>{column.columnType}</td><td>{column.nullable ? 'Sí' : 'No'}</td>
          <td>{column.defaultValue ?? '—'}</td><td>{column.extra || '—'}</td>
        </tr>)}</tbody>
      </table></div>
    </section>
    <section className="mysql-structure" aria-label="Índices">
      <h3>Índices</h3>
      {structure.indexes.length ? <ul>{structure.indexes.map((index) => <li key={index.name}>
        <strong>{index.name}</strong> · {index.method}{index.unique && ' · Único'} · {index.columns.map((column) => column ?? 'Expresión').join(', ')}
      </li>)}</ul> : <p className="db-help">Sin índices.</p>}
    </section>
    <section className="mysql-structure" aria-label="Restricciones">
      <h3>Restricciones</h3>
      {structure.constraints.length ? <ul>{structure.constraints.map((constraint) => <li key={constraint.name}>
        <strong>{constraint.name}</strong> · {constraint.kind} {constraint.columns.join(', ')}
        {constraint.referencedTable && <> → {constraint.referencedDatabase}.{constraint.referencedTable} ({constraint.referencedColumns.join(', ')})
          {constraint.updateRule && ` · UPDATE ${constraint.updateRule}`}{constraint.deleteRule && ` · DELETE ${constraint.deleteRule}`}
        </>}
      </li>)}</ul> : <p className="db-help">Sin restricciones visibles.</p>}
    </section>
  </>;
}

interface Browse {
  offsets: number[];
  sort?: MysqlRead['sort'];
  filter?: MysqlRead['filter'];
}

export interface TableActivity {
  busy: boolean;
  dirty: boolean;
  operationId: string | null;
}

export function MysqlTablePanel({ client, connection, table, revision, invalidate, writable, onActivity }: {
  client: MysqlClient; connection: MysqlConnection; table: MysqlTable;
  revision: number; invalidate(): void; writable: boolean; onActivity(activity: TableActivity): void;
}) {
  const [tab, setTab] = useState<'data' | 'structure'>('data');
  const [browse, setBrowse] = useState<Browse>({ offsets: [0] });
  const [filterValue, setFilterValue] = useState('');
  const [filterColumn, setFilterColumn] = useState('');
  const [nullFilter, setNullFilter] = useState(false);
  const [data, setData] = useState<{key: string; page?: MysqlPage; error?: string}>();
  const [metadata, setMetadata] = useState<{revision: number; structure?: MysqlStructure; error?: string}>();
  const [modal, setModal] = useState<'ddl' | 'import' | null>(null);
  const [record, setRecord] = useState<{mode: RecordMode; original: Fields}>();
  const [deletion, setDeletion] = useState<Fields>();
  const [inspection, setInspection] = useState<{columns: MysqlColumn[]; values: MysqlCell[]}>();
  const [busy, setBusy] = useState(false);
  const [feedback, setFeedback] = useState<{error?: string; message?: string}>();
  const offset = browse.offsets.at(-1) ?? 0;
  const { sort, filter } = browse;
  const key = JSON.stringify([revision, offset, sort, filter]);
  const page = data?.key === key ? data.page : undefined;
  const structure = metadata?.revision === revision ? metadata.structure ?? page?.structure : page?.structure;
  const target = `${table.database}.${table.name}`;
  const dirty = !!record || !!modal || !!deletion;
  const file = useMysqlTransfer(client, connection.id);
  const operationId = file.operationId;
  useEffect(() => { onActivity({ busy, dirty, operationId }); }, [busy, dirty, operationId, onActivity]);
  useEffect(() => () => { onActivity({ busy: false, dirty: false, operationId: null }); }, [onActivity]);

  useEffect(() => {
    let current = true;
    if (tab !== 'data') return;
    void client.read({ connectionId: connection.id, table, offset, limit: 50, sort, filter }).then((value) => {
      if (current) setData({ key, page: value });
    }).catch((error) => {
      if (current) setData({ key, error: errorMessage(error) });
    });
    return () => { current = false; };
  }, [tab, client, connection.id, table, offset, sort, filter, key]);

  useEffect(() => {
    let current = true;
    if (tab !== 'structure') return;
    void client.describe(connection.id, table).then((value) => {
      if (current) setMetadata({ revision, structure: value });
    }).catch((error) => {
      if (current) setMetadata({ revision, error: errorMessage(error) });
    });
    return () => { current = false; };
  }, [tab, client, connection.id, table, revision]);

  async function transfer(kind: 'import' | 'export') {
    setBusy(true);
    setFeedback(undefined);
    try {
      const rows = await file.start((id) => kind === 'import'
        ? client.importCsv(connection.id, id, table) : client.exportCsv(connection.id, id, table));
      if (rows === null) return;
      if (kind === 'import') invalidate();
      setFeedback({ message: `${rows} filas ${kind === 'import' ? 'importadas' : 'exportadas'}.` });
    } catch (failure) {
      setFeedback({ error: errorMessage(failure) });
    } finally {
      setBusy(false);
    }
  }

  async function remove(original: Fields) {
    setBusy(true);
    setFeedback(undefined);
    try {
      const affected = await client.mutate(connection.id, table, { kind: 'delete', original, confirmation: target });
      setFeedback({ message: `${affected} filas eliminadas.` });
      invalidate();
    } catch (failure) {
      setFeedback({ error: errorMessage(failure) });
    } finally {
      setBusy(false);
    }
  }

  return <section aria-label={target}>
    <div className="db-operation-bar">
      <strong>{target}</strong>
      {!!structure?.engine && <small>{structure.engine}</small>}
      <Action tip="Volver a consultar esta tabla" onClick={invalidate} disabled={busy}>Actualizar tabla</Action>
      <Action tip="Exportar columnas escribibles y datos de esta tabla a CSV" onClick={() => void transfer('export')} disabled={busy}>Exportar CSV</Action>
      {structure?.editable && <Action tip="Importar un CSV con encabezados" onClick={() => setModal('import')} disabled={busy}>Importar CSV</Action>}
      {writable && structure?.kind !== 'VIEW' && structure && <Action tip="Cambiar la tabla, una columna o un índice"
        onClick={() => setModal('ddl')} disabled={busy}>Operaciones de tabla</Action>}
    </div>
    <div className="db-tabs" aria-label="Vista de tabla">
      <button type="button" aria-pressed={tab === 'data'} onClick={() => setTab('data')}>Datos</button>
      <button type="button" aria-pressed={tab === 'structure'} onClick={() => setTab('structure')}>Estructura</button>
    </div>
    {feedback?.error && <p role="alert" className="db-error">{feedback.error}</p>}
    {feedback?.message && <p role="status" className="db-notice">{feedback.message}</p>}
    <MysqlTransferProgress transfer={file} />
    {busy && !file.operationId && <p role="status" className="db-help">Procesando operación…</p>}
    {tab === 'structure' && (metadata?.revision === revision && metadata.error ?
      <p role="alert" className="db-error">{metadata.error}</p> :
      structure ? <StructureView structure={structure} /> : <p role="status" className="db-help">Cargando estructura…</p>)}
    {tab === 'data' && (data?.key === key && data.error ?
      <p className="db-error" role="alert">{data.error}</p> : !page ?
      <p role="status" className="db-help">Cargando registros…</p> : <>
      <div className="db-operation-bar">
        {page.structure.editable && <Action tip="Insertar un nuevo registro" disabled={busy}
          onClick={() => setRecord({ mode: 'new', original: {} })}>Nuevo registro</Action>}
        {!!page.structure.columns.length && <form className="db-filter" onSubmit={(event) => {
          event.preventDefault();
          const column = page.structure.columns.find((entry) => entry.name === filterColumn) ?? page.structure.columns[0];
          setBrowse((previous) => ({
            ...previous, offsets: [0], filter: { column: column.name, value: nullFilter ? { kind: 'null' }
              : { kind: valueKind(column), value: filterValue } },
          }));
        }}>
          <select aria-label="Columna del filtro" value={filterColumn || page.structure.columns[0].name}
            onChange={(event) => setFilterColumn(event.target.value)}>
            {page.structure.columns.map((column) => <option key={column.name}>{column.name}</option>)}
          </select>
          <input aria-label="Valor exacto del filtro" value={filterValue} disabled={nullFilter}
            onChange={(event) => setFilterValue(event.target.value)} />
          <label><input type="checkbox" checked={nullFilter} onChange={(event) => setNullFilter(event.target.checked)} /> NULL</label>
          <button>Filtrar</button>
          {filter && <button type="button" onClick={() => setBrowse((previous) => ({ ...previous, offsets: [0], filter: undefined }))}>Limpiar filtro</button>}
        </form>}
      </div>
      {!page.structure.primaryKey.length && <p className="db-help">Sin clave primaria. La paginación puede cambiar de orden y la edición o eliminación de filas requiere SQL.</p>}
      <div className="db-table-scroll" tabIndex={0} aria-label={`Registros de ${target}`}>
        <table className="db-table">
          <thead><tr>{page.structure.columns.map((column) => <th key={column.name} scope="col"
            aria-sort={sort?.column === column.name ? sort.descending ? 'descending' : 'ascending' : 'none'}>
            <button type="button" className="mysql-sort" aria-label={`Ordenar por ${column.name}`} onClick={() => {
              setBrowse((previous) => ({ ...previous, offsets: [0], sort: { column: column.name,
                descending: previous.sort?.column === column.name && !previous.sort.descending } }));
            }}>{column.name}</button><small>{column.columnType}</small>
          </th>)}<th scope="col">Acciones</th></tr></thead>
          <tbody>{page.rows.map((row, index) => {
            const full = !row.some((cell) => cell.kind === 'preview');
            const original: Fields = Object.fromEntries(page.structure.columns.map((column, position) => [column.name, row[position]]));
            const editable = full && page.structure.editable && !!page.structure.primaryKey.length;
            return <tr key={offset + index}>
              {row.map((cell, position) => <td key={position} title={cellText(cell)} className={cell.kind === 'null' ? 'db-null' : undefined}>{cellText(cell)}</td>)}
              <td><div className="db-row-actions">
                <Action tip="Ver todos los campos disponibles" onClick={() => setInspection({ columns: page.structure.columns, values: row })}>Inspeccionar</Action>
                {full && page.structure.editable && <Action tip="Preparar copia del registro" disabled={busy}
                  onClick={() => setRecord({ mode: 'duplicate', original })}>Duplicar</Action>}
                {editable && <>
                  <Action tip="Editar el registro por su clave primaria" disabled={busy}
                    onClick={() => setRecord({ mode: 'edit', original })}>Editar</Action>
                  <Action tip="Eliminar el registro por su clave primaria" disabled={busy}
                    onClick={() => setDeletion(original)}>Eliminar</Action>
                </>}
              </div></td>
            </tr>;
          })}</tbody>
        </table>
        {!page.rows.length && <p className="db-empty">Sin registros.</p>}
      </div>
      <div className="db-pagination"><span>{page.rows.length ? `Filas ${offset + 1}–${offset + page.rows.length}` : '0 filas mostradas'}</span>
        <button type="button" disabled={browse.offsets.length < 2} onClick={() => setBrowse((previous) => ({
          ...previous, offsets: previous.offsets.slice(0, -1),
        }))}>Anterior</button>
        <button type="button" disabled={page.nextOffset === null} onClick={() => {
          const next = page.nextOffset;
          if (next !== null) setBrowse((previous) => ({ ...previous, offsets: [...previous.offsets, next] }));
        }}>Siguiente</button>
      </div>
    </>)}
    {record && structure && <RecordDialog columns={structure.columns} original={record.original} mode={record.mode}
      title={`${record.mode === 'edit' ? 'Editar' : record.mode === 'duplicate' ? 'Duplicar' : 'Crear'} registro en ${target}`}
      close={() => setRecord(undefined)}
      save={async (action) => {
        const count = await client.mutate(connection.id, table, action);
        setFeedback({ message: `${count} filas afectadas.` });
        setRecord(undefined);
        invalidate();
      }} />}
    {deletion && <ConfirmationDialog value={{
      message: `Eliminar de ${connection.name} · ${target} el registro con clave ${structure?.primaryKey.map((column) => `${column} = ${cellText(deletion[column])}`).join(', ')}.`,
      required: target, resolve: (accepted) => { if (accepted) void remove(deletion); },
    }} onClose={() => setDeletion(undefined)} />}
    {inspection && <Modal title={`Registro de ${target}`} onClose={() => setInspection(undefined)}>
      <dl className="mysql-inspection">
        {inspection.columns.map((column, index) => <div key={column.name}>
          <dt>{column.name}</dt><dd><pre>{cellText(inspection.values[index])}</pre></dd>
        </div>)}
      </dl>
      {inspection.values.some((cell) => cell.kind === 'preview') && <p className="db-help">Los valores marcados con «…» se muestran parcialmente. Exporta el CSV para obtener el valor completo.</p>}
    </Modal>}
    {modal === 'import' && <ConfirmationDialog value={{
      message: `Importar registros en ${connection.name} · ${target}. Usa los nombres de columnas como encabezados. \\N representa NULL y \\x indica binario hexadecimal.`,
      required: target, resolve: (accepted) => { if (accepted) void transfer('import'); },
    }} onClose={() => setModal(null)} />}
    {modal === 'ddl' && structure && <MysqlDdlDialog client={client} connection={connection} database={table.database} table={table}
      columns={structure.columns} indexes={structure.indexes.filter((index) => index.name !== 'PRIMARY').map((index) => index.name)}
      operations={['renameTable', 'truncateTable', 'dropTable', 'addColumn', 'dropColumn', 'addIndex',
        ...(structure.indexes.some((index) => index.name !== 'PRIMARY') ? ['dropIndex' as const] : [] )]}
      close={() => setModal(null)} done={(message) => { setModal(null); setFeedback({ message }); invalidate(); }} />}
  </section>;
}

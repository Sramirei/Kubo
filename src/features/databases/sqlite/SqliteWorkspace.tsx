import { useCallback, useEffect, useId, useRef, useState } from 'react';
import { Action, Modal } from '../Controls';
import { useDatabaseCloseGuard } from '../CloseCoordinator';
import { ConfirmationDialog, type Confirmation } from '../ConfirmationDialog';
import { errorMessage } from '../client';
import { QueryLibrary, recordExecution } from '../QueryLibrary';
import { SqlHighlight } from '../SqlHighlight';
import { CellPreview, RecordDialog } from './Cells';
import { StructurePanel } from './StructurePanel';
import {
  sqliteClient,
  type SqliteCell, type SqliteClient, type SqliteConnection, type SqliteObject,
  type SqliteOutcome, type SqlitePage, type SqliteProfile, type SqliteStructure, type SqliteTransfer,
} from './client';
import '../databases.css';
import './sqlite.css';

type Tab = 'data' | 'structure' | 'sqliteSql' | 'files';
const tabs: { id: Tab; label: string }[] = [
  { id: 'data', label: 'Datos' }, { id: 'structure', label: 'Estructura' },
  { id: 'sqliteSql', label: 'SQL' }, { id: 'files', label: 'Archivos' },
];
const draftKey = (connection: SqliteConnection) => `${connection.path}:${connection.readOnly}`;

export function SqliteWorkspace({ query, client = sqliteClient }: { query: string; client?: SqliteClient }) {
  const [connections, setConnections] = useState<SqliteConnection[]>([]);
  const [selectedId, setActiveId] = useState('');
  const activeId = connections.find(connection => connection.id === selectedId)?.id ?? connections[0]?.id ?? '';
  const [readOnly, setReadOnly] = useState(false);
  const [profiles, setProfiles] = useState<SqliteProfile[]>([]);
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [working, setWorking] = useState<string[]>([]);
  const [busy, setBusy] = useState('');
  const busyRef = useRef(false);
  const busyTask = useRef<Promise<void> | null>(null);
  const workspaceClosing = useRef(false);
  const activeRestore = useRef('');
  const [restoreId, setRestoreId] = useState('');
  const [restoreCancelling, setRestoreCancelling] = useState(false);
  const [error, setError] = useState('');
  const [confirmation, setConfirmation] = useState<Confirmation>();
  const filter = query.trim().toLowerCase();
  useDatabaseCloseGuard({ label: 'SQLite', busy: !!busy, dirty: Object.values(drafts).some(draft => draft.trim()) }, async () => {
    if (activeRestore.current) {
      workspaceClosing.current = true;
      try {
        await client.cancelTransfer(activeRestore.current).catch(() => undefined);
        await busyTask.current?.catch(() => undefined);
      } finally {
        workspaceClosing.current = false;
      }
    } else if (busyRef.current) {
      throw new Error('Termina o cierra el selector de archivos SQLite antes de cerrar Kubo.');
    }
  });

  useEffect(() => {
    let current = true;
    void client.profiles().then(value => { if (current) setProfiles(value); })
      .catch(reason => { if (current) setError(errorMessage(reason)); });
    return () => { current = false; };
  }, [client]);

  async function run(label: string, operation: () => Promise<void>) {
    if (busyRef.current) return;
    busyRef.current = true;
    setBusy(label);
    setError('');
    try {
      busyTask.current = operation();
      await busyTask.current;
    }
    catch (reason) { setError(errorMessage(reason)); }
    finally { busyTask.current = null; busyRef.current = false; setBusy(''); }
  }

  async function chose(label: string, choose: () => Promise<SqliteConnection | null>) {
    await run(label, async () => {
      const connection = await choose();
      if (!connection) return;
      if (workspaceClosing.current) {
        await client.disconnect(connection.id);
        return;
      }
      setConnections(current => current.some(open => open.id === connection.id) ? current : [...current, connection]);
      setActiveId(connection.id);
    });
  }

  function disconnect(id: string) {
    void run('Cerrando archivo…', async () => {
      await client.disconnect(id);
      removeConnection(id);
    });
  }

  function restore() {
    if (busyRef.current) return;
    const operationId = crypto.randomUUID();
    activeRestore.current = operationId;
    setRestoreId(operationId);
    setRestoreCancelling(false);
    void chose('Restaurando en un archivo nuevo…', async () => {
      try { return await client.restore(operationId); }
      finally { activeRestore.current = ''; setRestoreId(''); setRestoreCancelling(false); }
    });
  }

  async function cancelRestore() {
    if (!restoreId || restoreCancelling) return;
    setRestoreCancelling(true);
    try { await client.cancelTransfer(restoreId); }
    catch (reason) {
      if (activeRestore.current === restoreId) {
        setRestoreCancelling(false);
        setError(errorMessage(reason));
      }
    }
  }

  function removeConnection(id: string) {
    setConnections(current => current.filter(open => open.id !== id));
  }

  async function remember(id: string) {
    const profile = await client.saveProfile(id);
    setProfiles(previous => previous.some(item => item.id === profile.id) ? previous : [...previous, profile]);
  }

  function removeProfile(profile: SqliteProfile) {
    setConfirmation({
      message: `Quitar el perfil de ${profile.path}. El archivo seguirá disponible en su carpeta.`,
      resolve: accepted => {
        if (accepted) void run('Quitando perfil…', async () => {
          await client.removeProfile(profile.id);
          setProfiles(previous => previous.filter(item => item.id !== profile.id));
        });
      },
    });
  }

  return <section className="db-workspace sqlite-workspace" aria-label="Administrador SQLite">
    <div className="db-layout">
      <aside className="db-connections" aria-label="Archivos SQLite">
        <div className="db-pane-heading"><strong>Archivos SQLite</strong></div>
        <div className="sqlite-file-actions">
          <button type="button" className="db-primary" disabled={!!busy} onClick={() => void chose('Abriendo archivo…', () => client.open(readOnly))}>Abrir archivo…</button>
          <label className="sqlite-checkbox"><input type="checkbox" checked={readOnly} disabled={!!busy} onChange={event => setReadOnly(event.target.checked)} /> Solo lectura al abrir</label>
          <button type="button" disabled={!!busy} onClick={() => void chose('Creando base…', client.create)}>Crear archivo…</button>
          <button type="button" disabled={!!busy} onClick={restore}>Restaurar en archivo nuevo…</button>
        </div>
        {connections.map(connection => <div className="db-connection sqlite-open-file" key={connection.id}>
          <button type="button" aria-pressed={activeId === connection.id} aria-label={connection.readOnly ? `${connection.name}, solo lectura` : connection.name} onClick={() => setActiveId(connection.id)} title={connection.path}>
            <span>{connection.name}<small>{connection.readOnly ? 'Solo lectura' : 'Lectura y escritura'}</small></span>
          </button>
          <Action tip="Cerrar archivo SQLite" aria-label={`Cerrar ${connection.name}`} disabled={!!busy || working.includes(connection.id)} onClick={() => disconnect(connection.id)}>×</Action>
        </div>)}
        {!!profiles.length && <div className="sqlite-profile-list">
          <h3>Perfiles guardados</h3>
          {profiles.map(profile => <div className="sqlite-open-file db-connection" key={profile.id}>
            <button type="button" disabled={!!busy} title={profile.path} onClick={() => void chose('Abriendo perfil…', () => client.openProfile(profile.id))}>
              <span>{profile.name}<small>{profile.path}</small></span>
            </button>
            <Action tip="Quitar perfil guardado" disabled={!!busy} aria-label={`Quitar perfil ${profile.name}`} onClick={() => removeProfile(profile)}>×</Action>
          </div>)}
        </div>}
      </aside>
      <div className="db-main">
        {error && <p className="db-error" role="alert">{error}</p>}
        {busy && <div className="sqlite-operation-status">
          <p className="db-notice" role="status">{restoreCancelling ? 'Solicitando cancelación…' : busy}</p>
          {restoreId && <button type="button" disabled={restoreCancelling} onClick={() => void cancelRestore()}>Cancelar restauración</button>}
        </div>}
        {!activeId && <div className="db-welcome"><h3>Abre o crea una base SQLite</h3><p>Selecciona un archivo local para explorar sus tablas y ejecutar SQL.</p></div>}
        {connections.map(connection => <div key={connection.id} hidden={connection.id !== activeId}>
          <FileWorkspace client={client} connection={connection} active={connection.id === activeId} filter={filter}
            draft={drafts[draftKey(connection)] ?? ''}
            onDraft={sql => setDrafts(previous => ({ ...previous, [draftKey(connection)]: sql }))}
            saved={profiles.some(profile => draftKey(profile) === draftKey(connection))}
            onRemember={() => remember(connection.id)}
            onClosed={() => removeConnection(connection.id)}
            onWorking={isWorking => setWorking(previous => isWorking ? [...previous, connection.id] : previous.filter(id => id !== connection.id))} />
        </div>)}
      </div>
    </div>
    {confirmation && <ConfirmationDialog value={confirmation} onClose={() => setConfirmation(undefined)} />}
  </section>;
}

type Editor = { mode: 'insert' | 'update' | 'duplicate'; page: SqlitePage; row?: SqliteCell[]; object: string };
type Snapshot<T> = { key: string; value?: T; error?: string };
type NativeJob = { id: string; started: boolean; cancelled: boolean };

function FileWorkspace({ client, connection, active, filter, draft, onDraft, saved, onRemember, onWorking, onClosed }: {
  client: SqliteClient;
  connection: SqliteConnection;
  active: boolean;
  filter: string;
  draft: string;
  onDraft(sql: string): void;
  saved: boolean;
  onRemember(): Promise<void>;
  onWorking(value: boolean): void;
  onClosed(): void;
}) {
  const { id, path, readOnly } = connection;
  const tabId = useId();
  const [tab, setTab] = useState<Tab>('data');
  const [catalog, setCatalog] = useState<Snapshot<SqliteObject[]>>();
  const [selected, select] = useState('');
  const [revision, setRevision] = useState(0);
  const [data, setData] = useState<Snapshot<SqlitePage>>();
  const [structureState, setStructure] = useState<Snapshot<SqliteStructure>>();
  const [searchInput, setSearchInput] = useState('');
  const [search, setSearch] = useState('');
  const [sort, setSort] = useState('');
  const [descending, setDescending] = useState(false);
  const [offsets, setOffsets] = useState([0]);
  const offset = offsets.at(-1) ?? 0;
  const [editor, openEditor] = useState<Editor>();
  const [operation, setOperation] = useState('');
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [confirmation, setConfirmation] = useState<Confirmation>();
  const [preview, setPreview] = useState<{ sql: string; schemaOnly: boolean }>();
  const [operationId, setOperationId] = useState('');
  const [transferId, setTransferId] = useState('');
  const [cancelling, setCancelling] = useState(false);
  const [timeout, setTimeoutValue] = useState(15);
  const [outcome, setOutcome] = useState<SqliteOutcome>();
  const [typed, setTyped] = useState(true);
  const operationAccess = useRef(false);
  const closing = useRef(false);
  const activeSql = useRef<NativeJob | null>(null);
  const activeTransfer = useRef<NativeJob | null>(null);
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  const enqueue = useCallback(<T,>(task: () => Promise<T>) => {
    const tracking = queue.current.then(task);
    queue.current = tracking.catch(() => undefined);
    return tracking;
  }, []);

  useDatabaseCloseGuard({ label: `SQLite · ${connection.name}`, busy: !!operation, dirty: !!editor || !!preview }, async () => {
    closing.current = true;
    try {
      const job = activeSql.current;
      if (job) {
        job.cancelled = true;
        if (job.started) await client.cancel(id, job.id).catch(() => undefined);
      }
      const transfer = activeTransfer.current;
      if (transfer) {
        transfer.cancelled = true;
        if (transfer.started) await client.cancelTransfer(transfer.id).catch(() => undefined);
      }
      await queue.current;
      await client.disconnect(id);
      onClosed();
    } catch (reason) {
      closing.current = false;
      throw reason;
    }
  });

  const objects = catalog?.value ?? [];
  const object = objects.find(item => item.name === selected);
  const name = object?.name ?? '';
  const pageKey = JSON.stringify([name, search, sort, descending, offset, revision]);
  const structureKey = JSON.stringify([name, revision]);
  const page = data?.key === pageKey ? data.value : undefined;
  const structure = structureState?.key === structureKey ? structureState.value : undefined;
  const tableWritable = !readOnly && object?.kind === 'table';
  const blocked = !!operation;
  const catalogError = catalog?.key === String(revision) ? catalog.error : undefined;
  const readError = tab === 'data' && data?.key === pageKey ? data.error : undefined;
  const structureError = tab === 'structure' && structureState?.key === structureKey ? structureState.error : undefined;

  useEffect(() => {
    if (!active || blocked || closing.current) return;
    let current = true;
    const key = String(revision);
    void enqueue(async () => {
      if (!current) return;
      try {
        const value = await client.catalog(id);
        if (current) setCatalog({ key, value });
      } catch (reason) {
        if (current) setCatalog(previous => ({ key, value: previous?.value, error: errorMessage(reason) }));
      }
    });
    return () => { current = false; };
  }, [active, blocked, client, enqueue, id, revision]);

  useEffect(() => {
    if (!active || blocked || closing.current || !name || tab !== 'data') return;
    let current = true;
    void enqueue(async () => {
      if (!current) return;
      try {
        const value = await client.read({ id, object: name, limit: 25, offset, filter: search || null, sort: sort || null, descending });
        if (current) setData({ key: pageKey, value });
      } catch (reason) {
        if (current) setData({ key: pageKey, error: errorMessage(reason) });
      }
    });
    return () => { current = false; };
  }, [active, blocked, client, descending, enqueue, id, name, offset, pageKey, search, sort, tab]);

  useEffect(() => {
    if (!active || blocked || closing.current || !name || tab !== 'structure') return;
    let current = true;
    void enqueue(async () => {
      if (!current) return;
      try {
        const value = await client.describe(id, name);
        if (current) setStructure({ key: structureKey, value });
      } catch (reason) {
        if (current) setStructure({ key: structureKey, error: errorMessage(reason) });
      }
    });
    return () => { current = false; };
  }, [active, blocked, client, enqueue, id, name, structureKey, tab]);

  async function run(label: string, task: () => Promise<void>) {
    if (operationAccess.current || closing.current) return;
    operationAccess.current = true;
    setOperation(label);
    onWorking(true);
    setError('');
    setNotice('');
    try { await enqueue(task); }
    catch (reason) { setError(errorMessage(reason)); }
    finally { operationAccess.current = false; setOperation(''); onWorking(false); }
  }

  function reload() {
    setRevision(value => value + 1);
    setError('');
  }

  function selectObject(name: string) {
    select(name);
    setOffsets([0]);
    setSearch('');
    setSearchInput('');
    setSort('');
    setDescending(false);
    setError('');
    if (tab === 'sqliteSql' || tab === 'files') setTab('data');
  }

  function saveRecord(editor: Editor, values: Record<string, SqliteCell>) {
    void run('Guardando registro…', async () => {
      const action = editor.mode === 'update' ? 'update' : 'insert';
      await client.mutate({ id, object: editor.object, schemaVersion: editor.page.schemaVersion, action, original: action === 'update' ? editor.row : undefined, values });
      openEditor(undefined);
      setNotice('Registro guardado.');
      reload();
    });
  }

  function deleteRecord(page: SqlitePage, row: SqliteCell[], object: string) {
    setConfirmation({
      message: `Eliminar el registro seleccionado de ${object} en ${path}. SQLite aplicará las relaciones y triggers definidos en la tabla.`,
      resolve: accepted => {
        if (!accepted) return;
        void run('Eliminando registro…', async () => {
          await client.mutate({ id, object, schemaVersion: page.schemaVersion, action: 'delete', original: row, confirmation: object });
          setNotice('Registro eliminado.');
          reload();
        });
      },
    });
  }

  function requestSql(sql: string, schemaOnly = false) {
    if (!sql.trim() || blocked || (!schemaOnly && (!Number.isInteger(timeout) || timeout < 1 || timeout > 120))) return;
    if (readOnly && !schemaOnly) {
      executeSql(sql, false);
    } else {
      setPreview({ sql, schemaOnly });
    }
  }

  function executeSql(sql: string, schemaOnly: boolean) {
    if (operationAccess.current || closing.current) return;
    setPreview(undefined);
    const start = performance.now();
    const operationId = crypto.randomUUID();
    const job = { id: operationId, started: false, cancelled: false };
    activeSql.current = job;
    setOperationId(operationId);
    setCancelling(false);
    setOutcome(undefined);
    void run(schemaOnly ? 'Aplicando estructura…' : 'Ejecutando SQL…', async () => {
      try {
        if (job.cancelled) throw new Error('Consulta cancelada antes de ejecutarla.');
        job.started = true;
        const result = await client.execute({ id, operationId, sql, timeoutSeconds: schemaOnly ? 15 : timeout, schemaOnly, confirmation: path });
        if (schemaOnly) setNotice('Cambio de estructura aplicado.');
        else setOutcome(result);
        void recordExecution('sqlite', result.elapsedMs, true, result.statements.length).catch(() => undefined);
        reload();
      } catch (reason) {
        void recordExecution('sqlite', Math.max(0, Math.round(performance.now() - start)), false, 0).catch(() => undefined);
        throw reason;
      } finally {
        activeSql.current = null;
        setOperationId('');
        setCancelling(false);
      }
    });
  }

  async function cancelSql() {
    const job = activeSql.current;
    if (!job || cancelling) return;
    setCancelling(true);
    job.cancelled = true;
    if (!job.started) return;
    try { await client.cancel(id, job.id); }
    catch (reason) {
      if (activeSql.current === job) { setError(errorMessage(reason)); setCancelling(false); }
    }
  }

  function runTransfer(label: string, task: (operationId: string) => Promise<void>) {
    if (operationAccess.current || closing.current) return;
    const job = { id: crypto.randomUUID(), started: false, cancelled: false };
    activeTransfer.current = job;
    setTransferId(job.id);
    setCancelling(false);
    void run(label, async () => {
      try {
        if (job.cancelled) throw new Error('Transferencia SQLite cancelada antes de iniciarse.');
        job.started = true;
        await task(job.id);
      } finally {
        activeTransfer.current = null;
        setTransferId('');
        setCancelling(false);
      }
    });
  }

  async function cancelTransfer() {
    const job = activeTransfer.current;
    if (!job || cancelling) return;
    job.cancelled = true;
    setCancelling(true);
    if (!job.started) return;
    try { await client.cancelTransfer(job.id); }
    catch (reason) {
      if (activeTransfer.current === job) { setError(errorMessage(reason)); setCancelling(false); }
    }
  }

  function transferDone(label: string, result: SqliteTransfer | null) {
    if (result) setNotice(`${label} · ${result.rows === null ? '' : `${result.rows} filas · `}${result.bytes.toLocaleString()} bytes · ${result.path}`);
  }

  function importCsv(object: string) {
    setConfirmation({
      message: `Importar y añadir filas a ${object} en ${path}. SQLite revertirá la importación si una fila no se puede guardar.`,
      resolve: accepted => {
        if (!accepted) return;
        runTransfer('Importando CSV…', async operationId => {
          const result = await client.importCsv(id, object, typed, operationId);
          transferDone('Importación completada', result);
          if (result) reload();
        });
      },
    });
  }

  function useFavorite(sql: string) {
    if (!draft.trim() || draft === sql) {
      onDraft(sql);
      return;
    }
    setConfirmation({
      message: `Sustituir el borrador SQL de ${connection.name} por el favorito seleccionado.`,
      resolve: accepted => { if (accepted) onDraft(sql); },
    });
  }

  return <div className="sqlite-file">
    <div className="db-pane-heading">
      <div><h3>{connection.name}</h3><small>{path}{readOnly && ' · Solo lectura'}</small></div>
      <div className="db-operation-bar">
        <Action tip="Actualizar esquema y datos del archivo" disabled={blocked} onClick={reload}>Actualizar</Action>
        <Action tip="Guardar la ruta del archivo en Kubo" disabled={blocked || saved} onClick={() => void run('Guardando perfil…', async () => {
          await onRemember();
          setNotice('Perfil guardado.');
        })}>{saved ? 'Perfil guardado' : 'Guardar perfil'}</Action>
      </div>
    </div>
    <div className="sqlite-work-area">
      <aside className="sqlite-object-list" aria-label="Objetos SQLite">
        <h4>Objetos</h4>
        {!catalog?.value && !catalogError && <p className="db-empty">Cargando catálogo…</p>}
        {catalog?.value && objects.length === 0 && <p className="db-empty">El archivo aún no tiene tablas ni vistas.</p>}
        {objects.filter(item => item.name.toLowerCase().includes(filter)).map(item => {
          const kind = item.kind === 'view' ? 'Vista' : item.kind === 'virtual' ? 'Tabla virtual' : 'Tabla';
          return <button type="button" key={item.name} disabled={!!editor || blocked} aria-pressed={selected === item.name}
            aria-label={`${item.name} (${kind})`} onClick={() => selectObject(item.name)}>
            <span>{item.name}</span><small>{kind}</small>
          </button>;
        })}
        {!!filter && objects.length > 0 && objects.every(item => !item.name.toLowerCase().includes(filter)) && <p className="db-empty">Sin coincidencias.</p>}
      </aside>
      <div className="sqlite-content">
        <div className="db-tabs" role="tablist" aria-label="Herramientas SQLite"
          onKeyDown={event => {
            if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
            event.preventDefault();
            const index = tabs.findIndex(item => item.id === tab);
            const next = event.key === 'Home' ? 0 : event.key === 'End' ? tabs.length - 1 : (index + (event.key === 'ArrowRight' ? 1 : -1) + tabs.length) % tabs.length;
            setTab(tabs[next].id);
            event.currentTarget.querySelectorAll('button')[next]?.focus();
          }}>
          {tabs.map(item => <button key={item.id} type="button" role="tab" id={`${tabId}-${item.id}`} aria-controls={`${tabId}-panel`} aria-selected={tab === item.id}
            tabIndex={tab === item.id ? 0 : -1} onClick={() => setTab(item.id)}>{item.label}</button>)}
        </div>
        <section role="tabpanel" id={`${tabId}-panel`} aria-labelledby={`${tabId}-${tab}`}>
          {(error || catalogError || readError || structureError) && !editor && <p className="db-error" role="alert">{error || catalogError || readError || structureError}</p>}
          {operation && <div className="sqlite-operation-status">
            <p className="db-notice" role="status">{cancelling ? 'Solicitando cancelación…' : operation}</p>
            {operationId && <button type="button" disabled={cancelling} onClick={() => void cancelSql()}>Cancelar consulta</button>}
            {transferId && <button type="button" disabled={cancelling} onClick={() => void cancelTransfer()}>Cancelar operación</button>}
          </div>}
          {notice && <p className="db-notice" role="status">{notice}</p>}
          {tab === 'data' && (!object ? <p className="db-empty">Selecciona una tabla o vista para abrir los datos.</p> : <>
            <div className="db-operation-bar">
              {tableWritable && <button type="button" className="db-primary" disabled={blocked || !page} onClick={() => page && openEditor({ mode: 'insert', page, object: name })}>Nuevo registro</button>}
              <form className="sqlite-filter-form" onSubmit={event => { event.preventDefault(); setSearch(searchInput); setOffsets([0]); }}>
                <label>Buscar valor<input value={searchInput} maxLength={256} disabled={blocked} onChange={event => setSearchInput(event.target.value)} /></label>
                <button disabled={blocked}>Buscar</button>
                {search && <button type="button" disabled={blocked} onClick={() => { setSearch(''); setSearchInput(''); setOffsets([0]); }}>Limpiar</button>}
              </form>
            </div>
            {page && <DataTable page={page} busy={blocked} writable={tableWritable} sort={sort} descending={descending}
              onSort={column => { setDescending(column === sort ? !descending : false); setSort(column); setOffsets([0]); }}
              onEdit={(mode, row) => openEditor({ mode, row, page, object: name })}
              onDelete={row => deleteRecord(page, row, name)} />}
            {!page && !blocked && !readError && <p className="db-empty">Cargando datos…</p>}
            {(page || offsets.length > 1) && <div className="db-pagination">
              <span>{page?.rows.length ? `Filas ${page.offset + 1}–${page.offset + page.rows.length}` : page ? 'Sin filas en esta página' : ''}</span>
              <button type="button" disabled={blocked || offsets.length < 2} onClick={() => setOffsets(previous => previous.slice(0, -1))}>Anterior</button>
              <button type="button" disabled={blocked || page?.nextOffset == null} onClick={() => {
                if (page?.nextOffset != null) setOffsets(previous => [...previous, page.nextOffset as number]);
              }}>Siguiente</button>
            </div>}
          </>)}
          {tab === 'structure' && <StructurePanel key={name} object={object} structure={structure} writable={!readOnly}
            busy={blocked} onApply={sql => requestSql(sql, true)} />}
          {tab === 'sqliteSql' && <SqlPanel draft={draft} onDraft={onDraft} timeout={timeout} onTimeout={setTimeoutValue}
            outcome={outcome} blocked={blocked} onExecute={requestSql} onFavorite={useFavorite} />}
          {tab === 'files' && <div className="db-operations">
            <div><h4>Respaldo SQLite</h4><p>Copia consistente del archivo abierto. El destino debe ser un archivo nuevo.</p>
              <button type="button" disabled={blocked} onClick={() => runTransfer('Generando respaldo SQLite…', async operationId => {
                transferDone('Respaldo guardado', await client.backup(id, operationId));
              })}>Guardar respaldo…</button>
            </div>
            {object && <div>
              <h4>CSV · {object.name}</h4>
              <p>El CSV tipado de Kubo distingue NULL, textos, números exactos y valores binarios.</p>
              <button type="button" disabled={blocked} onClick={() => runTransfer('Exportando CSV…', async operationId => {
                transferDone('CSV guardado', await client.exportCsv(id, name, operationId));
              })}>Exportar CSV tipado…</button>
              {tableWritable && <>
                <label>Formato de importación<select value={typed ? 'typed' : 'plain'} disabled={blocked} onChange={event => setTyped(event.target.value === 'typed')}>
                  <option value="typed">CSV tipado de Kubo</option><option value="plain">CSV con valores de texto</option>
                </select></label>
                <button type="button" disabled={blocked} onClick={() => importCsv(name)}>Importar CSV…</button>
              </>}
            </div>}
            {!object && <p>Selecciona un objeto para exportar o importar CSV.</p>}
          </div>}
        </section>
      </div>
    </div>
    {editor && <RecordDialog mode={editor.mode} columns={editor.page.columns} row={editor.row} busy={blocked} error={error}
      onClose={() => { openEditor(undefined); setError(''); }} onSave={values => saveRecord(editor, values)} />}
    {confirmation && <ConfirmationDialog value={confirmation} onClose={() => setConfirmation(undefined)} />}
    {preview && <Modal title={preview.schemaOnly ? 'Aplicar cambio de estructura' : 'Ejecutar SQL'} onClose={() => setPreview(undefined)}>
      <p>Archivo de destino <strong className="sqlite-path">{path}</strong></p>
      <pre className="sqlite-value" tabIndex={0}><SqlHighlight sql={preview.sql} /></pre>
      <p className="db-help">El script se aplica en una transacción. SQLite puede ejecutar los triggers y acciones de claves foráneas de este archivo.</p>
      <div className="db-form-actions">
        <button type="button" onClick={() => setPreview(undefined)}>Cancelar</button>
        <button type="button" className="db-primary" onClick={() => executeSql(preview.sql, preview.schemaOnly)}>Confirmar y ejecutar</button>
      </div>
    </Modal>}
  </div>;
}

function DataTable({ page, busy, writable, sort, descending, onSort, onEdit, onDelete }: {
  page: SqlitePage;
  busy: boolean;
  writable: boolean;
  sort: string;
  descending: boolean;
  onSort(column: string): void;
  onEdit(mode: 'update' | 'duplicate', row: SqliteCell[]): void;
  onDelete(row: SqliteCell[]): void;
}) {
  const keys = page.columns.flatMap((column, index) => column.primaryKeyOrder > 0 ? [index] : []);
  return <>
    {writable && !keys.length && <p className="db-help">Añade una clave primaria para editar o eliminar filas desde la tabla.</p>}
    <div className="db-table-scroll" tabIndex={0} aria-label="Datos SQLite">
      <table className="db-table">
        <thead><tr>{page.columns.map(column => <th key={column.name} scope="col"
          aria-sort={sort === column.name ? (descending ? 'descending' : 'ascending') : undefined}>
          <button type="button" className="sqlite-column-sort" disabled={busy} onClick={() => onSort(column.name)}>{column.name}{sort === column.name && (descending ? ' ↓' : ' ↑')}</button>
          <small>{column.declaredType || 'Sin tipo declarado'}{column.primaryKeyOrder > 0 && ' · PK'}</small>
        </th>)}{writable && <th scope="col">Acciones</th>}</tr></thead>
        <tbody>{page.rows.map((row, index) => {
          const identifiable = keys.length > 0 && keys.every(key => row[key].kind !== 'null');
          const number = page.offset + index + 1;
          return <tr key={number}>{row.map((cell, column) => <td key={page.columns[column].name}><CellPreview cell={cell} column={page.columns[column].name} row={number} /></td>)}
            {writable && <td><div className="db-row-actions">
              <button type="button" disabled={busy || !identifiable} aria-label={`Editar fila ${number}`} onClick={() => onEdit('update', row)}>Editar</button>
              <button type="button" disabled={busy} aria-label={`Duplicar fila ${number}`} onClick={() => onEdit('duplicate', row)}>Duplicar</button>
              <button type="button" disabled={busy || !identifiable} aria-label={`Eliminar fila ${number}`} onClick={() => onDelete(row)}>Eliminar</button>
            </div></td>}
          </tr>;
        })}</tbody>
      </table>
    </div>
    {page.rows.length === 0 && <p className="db-empty">No hay filas en esta página.</p>}
  </>;
}

function SqlPanel({ draft, onDraft, timeout, onTimeout, outcome, blocked, onExecute, onFavorite }: {
  draft: string;
  onDraft(sql: string): void;
  timeout: number;
  onTimeout(value: number): void;
  outcome: SqliteOutcome | undefined;
  blocked: boolean;
  onExecute(sql: string): void;
  onFavorite(sql: string): void;
}) {
  const textarea = useRef<HTMLTextAreaElement>(null);
  const highlight = useRef<HTMLPreElement>(null);
  const [resultIndex, selectResult] = useState(0);
  const [hasSelection, setHasSelection] = useState(false);
  const result = outcome?.statements[resultIndex] ?? outcome?.statements[0];
  const invalidTime = !Number.isInteger(timeout) || timeout < 1 || timeout > 120;
  function execute(selection: boolean) {
    const start = textarea.current?.selectionStart ?? 0;
    const end = textarea.current?.selectionEnd ?? 0;
    const sql = selection ? draft.slice(start, end) : draft;
    if (!blocked && sql.trim() && !invalidTime) {
      selectResult(0);
      onExecute(sql);
    }
  }
  return <div className="db-sql">
    <label className="db-sql-input">Editor SQL SQLite
      <div className="db-code">
        <pre ref={highlight} aria-hidden="true"><SqlHighlight sql={draft} /></pre>
        <textarea ref={textarea} aria-label="Editor SQL SQLite" value={draft} spellCheck={false}
          onChange={event => {
            onDraft(event.target.value);
            setHasSelection(false);
          }}
          onSelect={event => setHasSelection(event.currentTarget.selectionStart !== event.currentTarget.selectionEnd)}
          onScroll={event => {
            if (highlight.current) {
              highlight.current.scrollTop = event.currentTarget.scrollTop;
              highlight.current.scrollLeft = event.currentTarget.scrollLeft;
            }
          }}
          onKeyDown={event => {
            if ((event.metaKey || event.ctrlKey) && event.key === 'Enter') {
              event.preventDefault();
              execute(event.currentTarget.selectionStart !== event.currentTarget.selectionEnd);
            }
          }} />
      </div>
    </label>
    <div className="db-operation-bar">
      <button type="button" className="db-primary" disabled={blocked || !draft.trim() || invalidTime} onClick={() => execute(false)}>Ejecutar script</button>
      <button type="button" disabled={blocked || !hasSelection || invalidTime} onMouseDown={event => event.preventDefault()}
        onClick={() => execute(true)}>Ejecutar selección</button>
      <label>Tiempo máximo (s)<input type="number" value={timeout || ''} min={1} max={120} disabled={blocked} onChange={event => onTimeout(Number(event.target.value))} /></label>
    </div>
    {outcome && result && <>
      <div className="db-result-tabs" aria-label="Resultados SQL">
        {outcome.statements.map((_, index) => <button type="button" key={index} aria-pressed={index === resultIndex} onClick={() => selectResult(index)}>Resultado {index + 1}</button>)}
      </div>
      <div className="db-result-heading">
        <span>{outcome.elapsedMs} ms</span>
        {result.columns.length > 0 && <span>{result.rows.length} filas mostradas</span>}
        {result.affectedRows !== null && <span>{result.affectedRows} cambios</span>}
        {result.truncated && <strong>Resultado parcial</strong>}
      </div>
      {!!result.columns.length && <div className="db-table-scroll" tabIndex={0} aria-label="Resultado de consulta">
        <table className="db-table">
          <thead><tr>{result.columns.map((column, index) => <th key={index} scope="col">{column}</th>)}</tr></thead>
          <tbody>{result.rows.map((row, index) => <tr key={index}>
            {row.map((cell, position) => <td key={position}><CellPreview cell={cell} column={result.columns[position]} row={index + 1} /></td>)}
          </tr>)}</tbody>
        </table>
      </div>}
    </>}
    <QueryLibrary engine="sqlite" query={draft} onUse={onFavorite} blocked={blocked} />
  </div>;
}

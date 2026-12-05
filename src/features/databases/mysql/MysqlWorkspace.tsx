import {SERVICE_CONNECTION_EVENT,takeServiceConnection} from '../../services/types';
import { useEffect, useMemo, useState } from 'react';
import { Database, Plus, RefreshCw } from 'lucide-react';
import { isTauri } from '@tauri-apps/api/core';
import { Action, Modal } from '../Controls';
import { ConfirmationDialog } from '../ConfirmationDialog';
import { useDatabaseCloseGuard } from '../CloseCoordinator';
import { errorMessage } from '../client';
import { isSystemDatabase, mysqlClient } from './client';
import type { MysqlClient, MysqlConnection, MysqlConnectionInput, MysqlDatabase, MysqlProfile, MysqlTable } from './client';
import { MysqlDdlDialog, MysqlRestoreDialog, MysqlImportSqlDialog } from './MysqlOperations';
import { MysqlSql, type SqlActivity } from './MysqlSql';
import { MysqlTablePanel, type TableActivity } from './MysqlTable';
import { MysqlAdmin } from './MysqlAdmin';
import { MysqlTransferProgress, useMysqlTransfer } from './MysqlTransfer';
import '../databases.css';
import './mysql.css';

interface Notice {
  error?: string;
  message?: string;
}

const labels: Record<keyof MysqlConnectionInput, string> = {
  name: 'Nombre de conexión',
  host: 'Host',
  port: 'Puerto',
  database: 'Base predeterminada',
  user: 'Usuario',
  password: 'Contraseña',
};

function ConnectDialog({ client, close, done, preset }: {
  preset?: Partial<MysqlConnectionInput>;
  client: MysqlClient; close(): void; done(connection: MysqlConnection, remember: boolean): void;
}) {
  const [input, setInput] = useState<MysqlConnectionInput>({
    name: 'MySQL local', host: '127.0.0.1', port: 3306, database: '', user: '', ...preset, password: '',
  });
  const [remember, setRemember] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  return <Modal title="Nueva conexión MySQL / MariaDB" busy={busy} onClose={close}>
    <form onSubmit={async (event) => {
      event.preventDefault();
      if (busy) return;
      setBusy(true);
      setError('');
      try {
        done(await client.connect(input), remember);
      } catch (failure) {
        setError(errorMessage(failure));
      } finally {
        setInput((previous) => ({ ...previous, password: '' }));
        setBusy(false);
      }
    }}>
      <div className="db-form-grid">
        {(Object.keys(labels) as Array<keyof MysqlConnectionInput>).map((key) => <label key={key}>{labels[key]}
          <input name={key} type={key === 'password' ? 'password' : key === 'port' ? 'number' : 'text'}
            value={input[key]} required={key !== 'password' && key !== 'database'} disabled={busy} spellCheck={false}
            autoComplete={key === 'password' ? 'new-password' : 'off'} min={key === 'port' ? 1 : undefined}
            max={key === 'port' ? 65535 : undefined} maxLength={key === 'password' ? 4096 : key === 'name' ? 100 : 256}
            onChange={(event) => setInput((previous) => ({ ...previous,
              [key]: key === 'port' ? Number(event.target.value) : event.target.value,
            }))} />
        </label>)}
      </div>
      <label className="mysql-check"><input type="checkbox" checked={remember} disabled={busy}
        onChange={(event) => setRemember(event.target.checked)} /> Guardar contraseña en el almacén seguro</label>
      <p className="db-help">El servidor debe estar activo en localhost, 127.0.0.1 o ::1. Puedes conectarte sin seleccionar una base predeterminada.</p>
      {error && <p role="alert" className="db-error">{error}</p>}
      <div className="db-form-actions">
        <button type="button" disabled={busy} onClick={close}>Cancelar</button>
        <button className="db-primary" disabled={busy}>{busy ? 'Conectando…' : 'Conectar'}</button>
      </div>
    </form>
  </Modal>;
}

function ConnectionList({ sessions, profiles, active, busy, select, reopen, forget }: {
  sessions: MysqlConnection[]; profiles: MysqlProfile[]; active: string | null; busy: boolean;
  select(id: string): void; reopen(id: string): void; forget(profile: MysqlProfile): void;
}) {
  return <>
    <div className="db-pane-heading"><strong>Conexiones</strong></div>
    {sessions.map((session) => <div className="db-connection" key={session.id}>
      <button type="button" aria-pressed={session.id === active} disabled={busy} onClick={() => select(session.id)}>
        <span>{session.name}<small>{session.product} · {session.host}:{session.port}</small></span>
      </button>
    </div>)}
    {profiles.length > 0 && <div className="mysql-profile-list">
      <p className="db-help">Perfiles guardados</p>
      {profiles.map((profile) => <div key={profile.id}>
        <Action tip={`Conectar como ${profile.user} en ${profile.host}:${profile.port}`} disabled={busy} onClick={() => reopen(profile.id)}>
          {profile.name}
        </Action>
        <Action tip="Eliminar perfil y credencial guardada" aria-label={`Olvidar ${profile.name}`} disabled={busy} onClick={() => forget(profile)}>×</Action>
      </div>)}
    </div>}
  </>;
}

function CatalogTree({ databases, selected, table, search, chooseDatabase, chooseTable }: {
  databases: MysqlDatabase[]; selected: string | null; table: MysqlTable | null; search: string;
  chooseDatabase(name: string): void; chooseTable(name: string, database: string): void;
}) {
  return <nav className="mysql-catalog" aria-label="Catálogo MySQL y MariaDB">
    {databases.length === 0 && <p className="db-empty">Sin bases visibles.</p>}
    {databases.map((database) => {
      const match = database.name.toLowerCase().includes(search);
      const tables = database.tables.filter((entry) => match || entry.name.toLowerCase().includes(search));
      if (!match && !tables.length) return null;
      return <div key={database.name} className="db-tree">
        <button type="button" className="mysql-database" aria-expanded={database.name === selected || !!search}
          aria-pressed={database.name === selected} onClick={() => chooseDatabase(database.name)} title={database.name}>
          <Database size={14} />{database.name}
        </button>
        {(database.name === selected || search) && <div className="mysql-tree-tables">
          {tables.length ? tables.map((entry) => <button type="button" key={entry.name} title={entry.name}
            aria-pressed={table?.database === database.name && table.name === entry.name}
            onClick={() => chooseTable(entry.name, database.name)}>{entry.name}{entry.kind === 'VIEW' && <small>Vista</small>}</button>) :
            <p className="db-help">Sin tablas o vistas.</p>}
        </div>}
      </div>;
    })}
  </nav>;
}

function SessionWorkspace({ client, connection, query, connections, disconnect }: {
  client: MysqlClient; connection: MysqlConnection; query: string;
  connections: React.ReactNode; disconnect(): void;
}) {
  const [revision, setRevision] = useState(0);
  const [catalog, setCatalog] = useState<{databases?: MysqlDatabase[]; error?: string}>();
  const [database, setDatabase] = useState<string | null>(connection.database || null);
  const [selected, setSelected] = useState<MysqlTable | null>(null);
  const [tab, setTab] = useState<'explorer' | 'sql' | 'admin'>('explorer');
  const [modal, setModal] = useState<'create' | 'database' | 'restore' | 'import' | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice>();
  const [sqlActivity, setSqlActivity] = useState<SqlActivity>({ operationId: null, dirty: false });
  const [tableActivity, setTableActivity] = useState<TableActivity>({ busy: false, dirty: false, operationId: null });
  const transfer = useMysqlTransfer(client, connection.id);
  const [closeSession, setCloseSession] = useState(false);
  const guardedBusy = busy || !!sqlActivity.operationId || tableActivity.busy || !!transfer.operationId;
  const guardedDirty = sqlActivity.dirty || tableActivity.dirty || !!modal;
  useDatabaseCloseGuard({ label: `${connection.product} · ${connection.name}`, busy: guardedBusy, dirty: guardedDirty }, async () => {
    if (sqlActivity.operationId) await client.cancel(connection.id, sqlActivity.operationId);
    const operationId = transfer.operationId ?? tableActivity.operationId;
    if (operationId) await client.cancelTransfer(connection.id, operationId);
    await client.disconnect(connection.id);
  });
  const initialCatalogLoaded = catalog?.databases !== undefined;
  const databaseVisible = catalog?.databases?.some((item) => item.name === database);
  const target = !initialCatalogLoaded || databaseVisible ? database : null;
  const object = useMemo(() => {
    if (!selected || selected.database !== target) return null;
    const table = catalog?.databases?.find((item) => item.name === selected.database)?.tables.find((item) => item.name === selected.name);
    return table ? selected : null;
  }, [selected, target, catalog?.databases]);

  useEffect(() => {
    let active = true;
    void client.catalog(connection.id).then((databases) => {
      if (active) setCatalog({ databases });
    }).catch((error) => {
      if (active) setCatalog((previous) => ({ ...previous, error: errorMessage(error) }));
    });
    return () => { active = false; };
  }, [client, connection.id, revision]);

  const refresh = () => setRevision((previous) => previous + 1);

  function chooseDatabase(name: string) {
    if (tableActivity.busy) return;
    setDatabase(name);
    setTab('explorer');
    if (selected?.database !== name) setSelected(null);
    setNotice(undefined);
  }

  function chooseTable(name: string, database: string) {
    if (tableActivity.busy) return;
    chooseDatabase(database);
    setSelected({ database, name });
  }

  async function backup() {
    if (!target) return;
    setBusy(true);
    setNotice(undefined);
    try {
      const rows = await transfer.start((id) => client.backup(connection.id, id, target));
      if (rows !== null) setNotice({ message: `Respaldo de ${target} guardado. ${rows} filas.` });
    } catch (failure) {
      setNotice({ error: errorMessage(failure) });
    } finally {
      setBusy(false);
    }
  }

  async function exportSql() {
    if (!target) return;
    setBusy(true);
    setNotice(undefined);
    try {
      const rows = await transfer.start((id) => client.exportSql(connection.id, id, target));
      if (rows !== null) setNotice({ message: `Volcado .sql de ${target} guardado. ${rows} filas.` });
    } catch (failure) {
      setNotice({ error: errorMessage(failure) });
    } finally {
      setBusy(false);
    }
  }

  const done = (message: string) => {
    setNotice({ message });
    setModal(null);
    refresh();
  };

  return <div className="db-layout">
    <aside className="db-connections">
      {connections}
      <div className="db-pane-heading"><strong>Bases de datos</strong><Action tip="Actualizar catálogo" aria-label="Actualizar catálogo" onClick={refresh}><RefreshCw size={14} /></Action></div>
      {catalog?.error && <p role="alert" className="db-error">{catalog.error}</p>}
      {!catalog && <p role="status" className="db-empty">Cargando catálogo…</p>}
      {catalog?.databases && <CatalogTree databases={catalog.databases} selected={target} table={object} search={query.trim().toLowerCase()}
        chooseDatabase={chooseDatabase} chooseTable={chooseTable} />}
    </aside>
    <div className="db-main">
      <div className="db-pane-heading"><div><strong>{connection.name}</strong>
        <small>{connection.product} {connection.version} · {connection.user}@{connection.host}:{connection.port}</small></div>
        <Action tip="Cerrar la sesión MySQL o MariaDB" disabled={busy || tableActivity.busy} onClick={() => {
          if (guardedBusy || guardedDirty) setCloseSession(true);
          else disconnect();
        }}>Desconectar</Action>
      </div>
      <div className="db-tabs mysql-tabs" aria-label="Herramientas MySQL y MariaDB">
        <button type="button" aria-pressed={tab === 'explorer'} onClick={() => setTab('explorer')}>Explorador</button>
        <button type="button" aria-pressed={tab === 'sql'} onClick={() => setTab('sql')}>SQL</button>
        <button type="button" aria-pressed={tab === 'admin'} onClick={() => setTab('admin')}>Usuarios y servidor</button>
      </div>
      <div hidden={tab !== 'sql'}>
        <MysqlSql client={client} connection={connection} database={target} onChanged={refresh} onActivity={setSqlActivity} />
      </div>
      {tab === 'admin' && <MysqlAdmin client={client} connection={connection}
        databases={catalog?.databases?.map((item) => item.name) ?? []} />}
      <div hidden={tab !== 'explorer'}>
        <div className="db-operation-bar">
          <Action tip="Crear una base local vacía" disabled={busy} onClick={() => setModal('create')}>Crear base</Action>
          <Action tip="Restaurar un respaldo de Kubo a una base nueva" disabled={busy} onClick={() => setModal('restore')}>Restaurar respaldo</Action>
          {target && !isSystemDatabase(target) && <>
            <Action tip="Crear una tabla o eliminar la base seleccionada" disabled={busy} onClick={() => setModal('database')}>Operaciones de base</Action>
            <Action tip={`Exportar ${target} como archivo .sql`} disabled={busy} onClick={() => void exportSql()}>Exportar .sql</Action>
            <Action tip={`Ejecutar un archivo .sql en ${target}`} disabled={busy} onClick={() => setModal('import')}>Importar .sql</Action>
            <Action tip={`Guardar un respaldo de ${target}`} disabled={busy} onClick={() => void backup()}>Respaldar base</Action>
          </>}
        </div>
        {modal !== 'restore' && modal !== 'import' && <MysqlTransferProgress transfer={transfer} />}
        {notice?.error && <p role="alert" className="db-error">{notice.error}</p>}
        {notice?.message && <p role="status" className="db-notice">{notice.message}</p>}
        {object ? <MysqlTablePanel key={JSON.stringify(object)} client={client} connection={connection} table={object}
          revision={revision} invalidate={refresh} writable={!isSystemDatabase(object.database)} onActivity={setTableActivity} /> :
          <p className="db-empty">{target ? `Selecciona una tabla o vista de ${target}.` : 'Selecciona una base de datos.'}</p>}
      </div>
      {modal === 'create' && <MysqlDdlDialog client={client} connection={connection} operations={['createDatabase']}
        close={() => setModal(null)} done={done} />}
      {modal === 'database' && target && <MysqlDdlDialog client={client} connection={connection} database={target}
        operations={['createTable', 'dropDatabase']} close={() => setModal(null)} done={done} />}
      {modal === 'import' && target && <MysqlImportSqlDialog client={client} connection={connection} database={target}
        transfer={transfer} close={() => setModal(null)} done={done} />}
      {modal === 'restore' && <MysqlRestoreDialog client={client} connection={connection} transfer={transfer} close={() => setModal(null)} done={done} />}
      {closeSession && <ConfirmationDialog value={{
        message: `Cerrar ${connection.name}. Kubo descartará los borradores y solicitará cancelar la consulta activa.`,
        resolve: (accepted) => { if (accepted) disconnect(); },
      }} onClose={() => setCloseSession(false)} />}
    </div>
  </div>;
}

export function MysqlWorkspace({ query, client = mysqlClient }: { query: string; client?: MysqlClient }) {
  const [sessions, setSessions] = useState<MysqlConnection[]>([]);
  const [active, setActive] = useState<string | null>(null);
  const [profiles, setProfiles] = useState<MysqlProfile[]>([]);
  const [connect, setConnect] = useState(false);
  const [preset,setPreset]=useState<Partial<MysqlConnectionInput>>();
  useEffect(()=>{const open=()=>{const config=takeServiceConnection('mysql');if(config){setPreset({name:config.name,host:'127.0.0.1',port:config.port,user:config.user,database:''});setConnect(true);}};open();window.addEventListener(SERVICE_CONNECTION_EVENT,open);return()=>window.removeEventListener(SERVICE_CONNECTION_EVENT,open);},[]);
  const [forget, setForget] = useState<MysqlProfile | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice>();
  const desktop = client !== mysqlClient || isTauri();

  useEffect(() => {
    let current = true;
    if (!desktop) return;
    void client.profiles().then((value) => {
      if (current) setProfiles(value);
    }).catch((error) => {
      if (current) setNotice({ error: errorMessage(error) });
    });
    return () => { current = false; };
  }, [client, desktop]);

  function add(connection: MysqlConnection) {
    setSessions((previous) => previous.some((session) => session.id === connection.id) ? previous : [...previous, connection]);
    setActive(connection.id);
    setConnect(false);
  }

  async function connected(connection: MysqlConnection, remember: boolean) {
    add(connection);
    setNotice(undefined);
    if (!remember) return;
    setBusy(true);
    try {
      setProfiles(await client.remember(connection.id));
    } catch (failure) {
      setNotice({ error: `Conexión abierta durante esta sesión. ${errorMessage(failure)}` });
    } finally {
      setBusy(false);
    }
  }

  async function openProfile(id: string) {
    setBusy(true);
    setNotice(undefined);
    try {
      add(await client.reconnect(id));
    } catch (failure) {
      setNotice({ error: errorMessage(failure) });
    } finally {
      setBusy(false);
    }
  }

  async function remove(profileId: string) {
    setBusy(true);
    setNotice(undefined);
    try {
      setProfiles(await client.forget(profileId));
      setNotice({ message: 'Perfil eliminado.' });
    } catch (failure) {
      setNotice({ error: errorMessage(failure) });
    } finally {
      setBusy(false);
    }
  }

  async function disconnect(id: string) {
    setNotice(undefined);
    try {
      await client.disconnect(id);
      setSessions((previous) => previous.filter((session) => session.id !== id));
      setActive((previous) => previous === id ? sessions.find((session) => session.id !== id)?.id ?? null : previous);
    } catch (failure) {
      setNotice({ error: errorMessage(failure) });
    }
  }

  const connections = <ConnectionList sessions={sessions} profiles={profiles} active={active} busy={busy}
    select={setActive} reopen={(id) => void openProfile(id)} forget={setForget} />;
  return <section className="db-workspace mysql-workspace" aria-label="MySQL y MariaDB">
    <div className="mysql-workspace-toolbar">
      <Action tip="Conectar a una instancia local de MySQL o MariaDB" className="db-primary"
        disabled={!desktop || busy} onClick={() => {setPreset(undefined);setConnect(true);}}><Plus size={16} /> Nueva conexión</Action>
    </div>
    {notice?.error && <p role="alert" className="db-error">{notice.error}</p>}
    {notice?.message && <p role="status" className="db-notice">{notice.message}</p>}
    {active ? sessions.map((session) => <div key={session.id} hidden={session.id !== active}>
      <SessionWorkspace client={client} connection={session} query={query} connections={connections}
        disconnect={() => void disconnect(session.id)} />
    </div>) : <div className="db-layout">
      <aside className="db-connections">{connections}</aside>
      <div className="db-main">
        <div className="db-welcome"><Database size={28} /><strong>MySQL / MariaDB</strong>
          <p>{desktop ? 'Conecta a un servidor local para explorar, consultar y administrar sus bases.' : 'Abre Kubo en el escritorio para conectarte a MySQL o MariaDB.'}</p></div>
      </div>
    </div>}
    {connect && <ConnectDialog preset={preset} client={client} close={() => setConnect(false)} done={(value, remember) => void connected(value, remember)} />}
    {forget && <ConfirmationDialog value={{
      message: `Eliminar el perfil ${forget.name} y su contraseña del almacén seguro.`,
      resolve: (accepted) => { if (accepted) void remove(forget.id); },
    }} onClose={() => setForget(null)} />}
  </section>;
}

import { useCallback, useEffect, useState } from 'react';
import { Database, FolderPlus, RefreshCw } from 'lucide-react';
import { isTauri } from '@tauri-apps/api/core';
import { errorMessage } from '../client';
import { Modal } from '../Controls';
import { ConfirmationDialog } from '../ConfirmationDialog';
import { useDatabaseCloseGuard } from '../CloseCoordinator';
import { CollectionWorkspace, emptyDraft } from './CollectionWorkspace';
import type { Draft } from './CollectionWorkspace';
import { TransferPanel } from './TransferPanel';
import { active, address, mongoClient, namespace } from './client';
import type { Catalog, Connection, MongoClient, Target, TransferJob } from './client';
import './mongo.css';

function profileList(value: unknown): Connection[] {
  if (!Array.isArray(value)) {
    throw new Error('No se pudo actualizar la lista de perfiles guardados: la respuesta no es válida.');
  }
  return value;
}

export function MongoWorkspace({ query, client = mongoClient }: { query: string; client?: MongoClient }) {
  const [connections, setConnections] = useState<Connection[]>([]);
  const [selectedId, setSelectedId] = useState('');
  const [profiles, setProfiles] = useState<Connection[]>([]);
  const [forget, setForget] = useState<Connection | null>(null);
  const [connecting, setConnecting] = useState(false);
  const [profileBusy, setProfileBusy] = useState(false);
  const [profileNotice, setProfileNotice] = useState('');
  const [error, setError] = useState('');
  useEffect(() => {
    if (client === mongoClient && !isTauri()) return;
    let alive = true;
    void client.profiles().then(result => { if (alive) setProfiles(profileList(result)); })
      .catch(reason => { if (alive) setError(errorMessage(reason)); });
    return () => { alive = false; };
  }, [client]);

  function connected(connection: Connection) {
    setConnections(current => current.some(item => item.id === connection.id) ? current : [...current, connection]);
    setSelectedId(connection.id);
    setConnecting(false);
  }

  async function profileAction(action: () => Promise<void>) {
    setProfileBusy(true);
    setProfileNotice('');
    setError('');
    try { await action(); }
    catch (reason) { setError(errorMessage(reason)); }
    finally { setProfileBusy(false); }
  }

  async function disconnect(id: string) {
    await profileAction(async () => {
      await client.disconnect(id);
      const remaining = connections.filter(item => item.id !== id);
      setConnections(remaining);
      setSelectedId(remaining.at(-1)?.id ?? '');
    });
  }

  return <section className="db-workspace mongo-workspace" aria-label="MongoDB">
    <div className="mongo-connections-bar">
      <div className="mongo-session-list" aria-label="Conexiones MongoDB">
        {connections.map(connection => <button key={connection.id} aria-pressed={selectedId === connection.id} onClick={() => setSelectedId(connection.id)}>
          <Database size={14} aria-hidden="true"/>{address(connection)}{connection.username && ` · ${connection.username}`}
        </button>)}
      </div>
      <button className="db-primary" onClick={() => setConnecting(true)}>Nueva conexión MongoDB</button>
    </div>
    {error && <p role="alert" className="db-error">{error}</p>}
    {profileNotice && <p role="status" className="db-notice">{profileNotice}</p>}
    {profiles.length > 0 && <details className="db-operations mongo-profiles">
      <summary>Perfiles MongoDB guardados</summary>
      {profiles.map(profile => <div className="db-operation-bar" key={profile.id}>
        <span>{address(profile)}{profile.username && ` · ${profile.username} @ ${profile.authDatabase}`}</span>
        <button disabled={profileBusy} onClick={() => void profileAction(async () => connected(await client.reconnect(profile.id)))}>Conectar perfil</button>
        <button disabled={profileBusy} onClick={() => setForget(profile)}>Eliminar perfil</button>
      </div>)}
    </details>}
    {!connections.length && <div className="db-main db-welcome">
      <Database size={30} aria-hidden="true"/><h2>No hay conexiones MongoDB</h2>
      <p>Conecta con un servidor MongoDB local que ya esté en ejecución.</p>
    </div>}
    {connections.map(connection => <div key={connection.id} hidden={connection.id !== selectedId}>
      <MongoConnection connection={connection} client={client} query={query}
        profileBusy={profileBusy}
        isSaved={profiles.some(profile => profile.host === connection.host && profile.port === connection.port
          && profile.username === connection.username && profile.authDatabase === connection.authDatabase)}
        onRemember={() => void profileAction(async () => {
          setProfiles(profileList(await client.remember(connection.id)));
          setProfileNotice('Perfil MongoDB guardado.');
        })}
        onDisconnect={() => void disconnect(connection.id)}/>
    </div>)}
    {connecting && <ConnectDialog client={client} onCancel={() => setConnecting(false)} onConnected={connected}/>}
    {forget && <ConfirmationDialog onClose={() => setForget(null)} value={{
      message: `Eliminar el perfil local ${address(forget)}${forget.username ? ` de ${forget.username}` : ''} y su credencial guardada.`,
      resolve: confirmed => {
        if (confirmed) void profileAction(async () => setProfiles(profileList(await client.forget(forget.id))));
      },
    }}/>}
  </section>;
}

function ConnectDialog({ client, onCancel, onConnected }: {
  client: MongoClient;
  onCancel(): void;
  onConnected(value: Connection): void;
}) {
  const [host, setHost] = useState('127.0.0.1');
  const [port, setPort] = useState('27017');
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [authDatabase, setAuthDatabase] = useState('admin');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  async function connect() {
    setBusy(true);
    setError('');
    try {
      const connection = await client.connect({ host: host.trim(), port: Number(port), username: username || null, password: password || null, authDatabase: authDatabase.trim() });
      setPassword('');
      onConnected(connection);
    } catch (reason) { setError(errorMessage(reason)); }
    finally { setBusy(false); }
  }
  return <Modal title="Conectar a MongoDB" onClose={onCancel} busy={busy}>
    <form onSubmit={event => { event.preventDefault(); if (!busy) void connect(); }}>
      <fieldset disabled={busy} className="db-form-grid mongo-fields">
        <label>Servidor local<input value={host} onChange={event => setHost(event.currentTarget.value)} required/></label>
        <label>Puerto<input type="number" min="1" max="65535" value={port} onChange={event => setPort(event.currentTarget.value)} required/></label>
        <label>Usuario<input value={username} autoComplete="username" onChange={event => setUsername(event.currentTarget.value)}/></label>
        <label>Contraseña<input value={password} type="password" autoComplete="new-password" onChange={event => setPassword(event.currentTarget.value)}/></label>
        <label>Base de autenticación<input value={authDatabase} onChange={event => setAuthDatabase(event.currentTarget.value)} required/></label>
      </fieldset>
      <p className="db-help">Si el servidor no requiere autenticación, deja en blanco el usuario y la contraseña.</p>
      {error && <p role="alert" className="db-error">{error}</p>}
      <div className="db-form-actions">
        <button type="button" onClick={onCancel} disabled={busy}>Cancelar</button>
        <button className="db-primary" disabled={busy}>{busy ? 'Conectando…' : 'Conectar'}</button>
      </div>
    </form>
  </Modal>;
}

function MongoConnection({ connection, client, query, profileBusy, isSaved, onRemember, onDisconnect }: {
  connection: Connection;
  client: MongoClient;
  query: string;
  profileBusy: boolean;
  isSaved: boolean;
  onRemember(): void;
  onDisconnect(): void;
}) {
  const [databases, setDatabases] = useState<string[] | null>(null);
  // result null: the read failed, which is not the same as an empty database.
  const [catalog, setCatalog] = useState<{ database: string; result: Catalog | null }>();
  const [database, setDatabase] = useState('');
  const [collection, setCollection] = useState('');
  const [revision, setRevision] = useState(0);
  const [drafts, setDrafts] = useState<Record<string, Draft>>({});
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(true);
  const [create, setCreate] = useState(false);
  const [drop, setDrop] = useState('');
  const [busy, setBusy] = useState(false);
  const [job, setJob] = useState<TransferJob | null>(null);
  const [collectionBusy, setCollectionBusy] = useState(false);
  const [transferBusy, setTransferBusy] = useState(false);
  const pendingRecord = Object.values(drafts).some(draft => draft.record);
  const [confirmDisconnect, setConfirmDisconnect] = useState(false);
  const { id } = connection;
  const operating = busy || collectionBusy || transferBusy || !!(job && active(job));
  const dirty = pendingRecord || Object.values(drafts).some(draft =>
    draft.filter !== emptyDraft.filter || draft.projection !== emptyDraft.projection
      || draft.sort !== emptyDraft.sort || draft.pipeline !== emptyDraft.pipeline);
  useDatabaseCloseGuard({ label: 'MongoDB', busy: operating, dirty }, () => client.disconnect(id));
  useEffect(() => {
    let alive = true;
    void client.catalog(id).then(value => {
      if (alive) { setDatabases(value.databases); setLoading(false); }
    }).catch(reason => {
      if (alive) { setError(errorMessage(reason)); setLoading(false); }
    });
    return () => { alive = false; };
  }, [client, id, revision]);
  useEffect(() => {
    if (!database) return;
    let alive = true;
    void client.catalog(id, database).then(result => { if (alive) setCatalog({ database, result }); })
      .catch(reason => { if (alive) { setCatalog({ database, result: null }); setError(errorMessage(reason)); } });
    return () => { alive = false; };
  }, [client, id, database, revision]);

  const refresh = useCallback(() => {
    setError('');
    setRevision(current => current + 1);
  }, []);
  function selectDb(name: string) {
    setDatabase(name);
    setCollection('');
    setError('');
  }
  function handleDisconnect() {
    if (pendingRecord) setConfirmDisconnect(true);
    else onDisconnect();
  }

  const objects = catalog?.database === database ? catalog.result?.collections : undefined;
  const collectionsFailed = catalog?.database === database && !catalog.result;
  const selection = objects?.find(item => item.name === collection);
  const target = selection ? { database, collection } : undefined;
  const draftKey = target ? JSON.stringify(target) : '';
  const search = query.trim().toLocaleLowerCase();
  const visibleDatabases = (databases ?? []).filter(name => !search || name === database || name.toLocaleLowerCase().includes(search));
  const visibleCollections = objects?.filter(item => !search || namespace({ database, collection: item.name }).toLocaleLowerCase().includes(search));
  const system = ['admin', 'config', 'local'].includes(database.toLowerCase());

  return <>
    <div className="db-operation-bar mongo-session-actions">
      <button type="button" onClick={onRemember} disabled={profileBusy}>
        {isSaved ? 'Actualizar perfil' : 'Guardar perfil'}
      </button>
      <button type="button" onClick={handleDisconnect} disabled={profileBusy || operating}>Desconectar MongoDB</button>
    </div>
    <div className="db-layout">
      <aside className="db-connections" aria-label="Catálogo MongoDB">
        <header className="db-pane-heading"><h2>Bases de datos</h2><button type="button" aria-label="Actualizar catálogo" title="Actualizar catálogo" onClick={refresh}><RefreshCw size={14}/></button></header>
        {loading && <p className="db-empty" role="status">Cargando bases…</p>}
        {!loading && <div className="db-connection mongo-tree">
          {visibleDatabases.map(name => <div key={name}>
            <button type="button" aria-expanded={name === database} onClick={() => selectDb(name === database ? '' : name)}>
              <Database size={14} aria-hidden="true"/><span>{name}</span>
            </button>
            {name === database && <div className="db-tree">
              {visibleCollections?.map(item => {
                const kind = item.kind === 'view' ? 'Vista' : item.kind === 'timeseries' ? 'Serie temporal' : '';
                return <button type="button" aria-pressed={item.name === collection} key={item.name}
                  aria-label={kind ? `${item.name} ${kind}` : item.name} onClick={() => setCollection(item.name)}>
                  <span>{item.name}</span>{kind && <small aria-hidden="true">{kind}</small>}
                </button>;
              })}
              {collectionsFailed && <p className="db-empty">No se pudieron leer las colecciones</p>}
              {!objects && !collectionsFailed && <p className="db-empty" role="status">Cargando colecciones…</p>}
              {objects && !visibleCollections?.length && <p className="db-empty">No hay colecciones visibles</p>}
            </div>}
          </div>)}
          {!databases ? <p className="db-empty">No se pudieron leer las bases</p> : !visibleDatabases.length && <p className="db-empty">No hay bases visibles</p>}
        </div>}
        <div className="db-operation-bar">
          <button type="button" onClick={() => setCreate(true)} disabled={busy}><FolderPlus size={14} aria-hidden="true"/> Nueva colección</button>
          {database && !system && <button type="button" onClick={() => setDrop(database)} disabled={busy || !!(job && active(job))}>Eliminar base</button>}
        </div>
      </aside>
      <section className="db-main" aria-label="Área de trabajo MongoDB">
        {error && <p role="alert" className="db-error">{error}</p>}
        {target && selection
          ? <CollectionWorkspace key={draftKey} client={client} id={id} target={target} info={selection} refresh={refresh} onBusy={setCollectionBusy}
              draft={drafts[draftKey] ?? emptyDraft}
              patch={change => setDrafts(current => ({ ...current, [draftKey]: { ...(current[draftKey] ?? emptyDraft), ...change } }))}/>
          : <div className="db-empty"><h2>{database || 'Explorar MongoDB'}</h2><p>Selecciona una colección para ver sus documentos.</p></div>}
        <TransferPanel client={client} id={id} database={database} target={target}
          writable={selection?.writable ?? false} job={job} onJob={setJob} onRefresh={refresh} onBusy={setTransferBusy}/>
      </section>
    </div>
    {create && <CreateCollection initial={system ? '' : database} busy={busy} close={() => setCreate(false)}
      create={async next => {
        setBusy(true);
        try {
          await client.admin({ id, target: next, action: 'createCollection' });
          setCreate(false);
          setDatabase(next.database);
          setCollection(next.collection);
          refresh();
        } finally { setBusy(false); }
      }}/>}
    {drop && <ConfirmationDialog onClose={() => setDrop('')} value={{
      message: `Eliminar la base ${drop} y todas sus colecciones en ${address(connection)}.`,
      required: drop,
      resolve: confirmed => {
        if (!confirmed) return;
        const name = drop;
        setBusy(true);
        setError('');
        void client.admin({ id, target: { database: name, collection: '' }, action: 'dropDatabase', confirmation: name })
          .then(() => { if (database === name) selectDb(''); refresh(); })
          .catch(reason => setError(errorMessage(reason))).finally(() => setBusy(false));
      },
    }}/>}
    {confirmDisconnect && <ConfirmationDialog onClose={() => setConfirmDisconnect(false)} value={{
      message: `Desconectar ${address(connection)} y descartar sus ediciones de documentos pendientes.`,
      resolve: confirmed => { if (confirmed) onDisconnect(); },
    }}/>}
  </>;
}

function CreateCollection({ initial, busy, close, create }: {
  initial: string; busy: boolean; close(): void; create(target: Target): Promise<void>;
}) {
  const [database, setDatabase] = useState(initial);
  const [collection, setCollection] = useState('');
  const [error, setError] = useState('');
  return <Modal title="Crear colección" busy={busy} onClose={close}>
    <form onSubmit={event => {
      event.preventDefault();
      if (busy) return;
      setError('');
      void create({ database: database.trim(), collection }).catch(reason => setError(errorMessage(reason)));
    }}>
      <fieldset className="db-form-grid mongo-fields" disabled={busy}>
        <label>Base de datos<input value={database} onChange={event => setDatabase(event.currentTarget.value)} required maxLength={63}/></label>
        <label>Nombre de la colección<input value={collection} onChange={event => setCollection(event.currentTarget.value)} required maxLength={255}/></label>
      </fieldset>
      <p className="db-help">MongoDB crea la base de datos si todavía no existe.</p>
      {error && <p role="alert" className="db-error">{error}</p>}
      <div className="db-form-actions">
        <button type="button" disabled={busy} onClick={close}>Cancelar</button>
        <button className="db-primary" disabled={busy}>Crear colección</button>
      </div>
    </form>
  </Modal>;
}

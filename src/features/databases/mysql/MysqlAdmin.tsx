import { useCallback, useEffect, useState } from 'react';
import { Modal } from '../Controls';
import { errorMessage } from '../client';
import { isSystemDatabase } from './client';
import type { MysqlAccount, MysqlClient, MysqlConnection, MysqlPrivilege, MysqlServer, MysqlUser, MysqlUserAction } from './client';

const privileges: Array<[MysqlPrivilege, string]> = [
  ['select', 'SELECT'], ['insert', 'INSERT'], ['update', 'UPDATE'], ['delete', 'DELETE'],
  ['create', 'CREATE'], ['alter', 'ALTER'], ['drop', 'DROP'], ['index', 'INDEX'], ['references', 'REFERENCES'],
  ['createView', 'CREATE VIEW'], ['showView', 'SHOW VIEW'], ['trigger', 'TRIGGER'], ['execute', 'EXECUTE'],
  ['createRoutine', 'CREATE ROUTINE'], ['alterRoutine', 'ALTER ROUTINE'], ['event', 'EVENT'],
  ['createTemporaryTables', 'CREATE TEMPORARY TABLES'], ['lockTables', 'LOCK TABLES'],
];
const presets: Array<[string, MysqlPrivilege[]]> = [
  ['Solo lectura', ['select', 'showView']],
  ['Lectura y escritura', ['select', 'insert', 'update', 'delete', 'showView', 'execute', 'createTemporaryTables']],
  ['Todos', privileges.map(([value]) => value)],
];

type Kind = MysqlUserAction['kind'];
const titles: Record<Kind, string> = {
  create: 'Crear usuario', setPassword: 'Cambiar contraseña', drop: 'Eliminar usuario',
  grant: 'Conceder privilegios', revoke: 'Revocar privilegios',
};

function UserDialog({ client, connection, kind, user, databases, close, done }: {
  client: MysqlClient; connection: MysqlConnection; kind: Kind; user?: MysqlUser; databases: string[];
  close(): void; done(message: string): void;
}) {
  const [name, setName] = useState(user?.user ?? '');
  const [host, setHost] = useState(user?.host ?? 'localhost');
  const [password, setPassword] = useState('');
  const [database, setDatabase] = useState(databases[0] ?? '');
  const [selected, setSelected] = useState<MysqlPrivilege[]>(presets[0][1]);
  const [confirmation, setConfirmation] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const account: MysqlAccount = { user: name, host: host.trim() };
  const target = `${account.user}@${account.host}`;
  const needsPassword = kind === 'create' || kind === 'setPassword';
  const needsDatabase = kind === 'grant' || kind === 'revoke';
  const valid = !!account.user && !!account.host && confirmation === target && (!needsPassword || !!password) &&
    (!needsDatabase || !!database) && (kind !== 'grant' || selected.length > 0);

  function action(): MysqlUserAction {
    switch (kind) {
      case 'create': case 'setPassword': return { kind, password };
      case 'drop': return { kind };
      case 'grant': return { kind, database, privileges: selected };
      case 'revoke': return { kind, database };
    }
  }

  return <Modal title={titles[kind]} onClose={close} busy={busy}>
    <form onSubmit={async (event) => {
      event.preventDefault();
      if (!valid || busy) return;
      setBusy(true);
      setError('');
      try {
        await client.userOperation(connection.id, account, action(), confirmation);
        done(`${titles[kind]}: ${target}.`);
      } catch (failure) {
        setError(errorMessage(failure));
      } finally {
        setBusy(false);
      }
    }}>
      <div className="db-form-grid">
        <label>Usuario <input value={name} required maxLength={80} disabled={busy || !!user} autoComplete="off"
          onChange={(event) => setName(event.target.value)} /></label>
        <label>Equipo de origen <input value={host} required maxLength={255} disabled={busy || !!user}
          onChange={(event) => setHost(event.target.value)} /></label>
        {needsPassword && <label>Contraseña <input type="password" value={password} required maxLength={256} disabled={busy}
          autoComplete="new-password" onChange={(event) => setPassword(event.target.value)} /></label>}
        {needsDatabase && <label>Base de datos <select value={database} required disabled={busy}
          onChange={(event) => setDatabase(event.target.value)}>
          {databases.map((entry) => <option key={entry}>{entry}</option>)}
        </select></label>}
      </div>
      {kind === 'grant' && <fieldset className="mysql-privileges" disabled={busy}>
        <legend>Privilegios que se añaden</legend>
        <div className="mysql-presets">{presets.map(([label, values]) =>
          <button type="button" key={label} onClick={() => setSelected(values)}>{label}</button>)}</div>
        {privileges.map(([value, label]) => <label key={value} className="mysql-check">
          <input type="checkbox" checked={selected.includes(value)} onChange={(event) => setSelected((current) =>
            event.target.checked ? [...current, value] : current.filter((item) => item !== value))} />{label}
        </label>)}
      </fieldset>}
      {kind === 'revoke' && <p className="db-help">Quita todos los privilegios concedidos sobre esa base. No modifica privilegios globales ni por tabla.</p>}
      <label className="db-confirm-input">Escribe {target} para confirmar
        <input aria-label="Confirmación de cuenta" value={confirmation} required autoComplete="off" disabled={busy}
          onChange={(event) => setConfirmation(event.target.value)} />
      </label>
      {error && <p role="alert" className="db-error">{error}</p>}
      <div className="db-form-actions">
        <button type="button" disabled={busy} onClick={close}>Cancelar</button>
        <button className={kind === 'drop' || kind === 'revoke' ? 'db-danger' : 'db-primary'} disabled={!valid || busy}>
          {busy ? 'Aplicando…' : 'Aplicar'}
        </button>
      </div>
    </form>
  </Modal>;
}

function Users({ client, connection, databases }: { client: MysqlClient; connection: MysqlConnection; databases: string[] }) {
  const [users, setUsers] = useState<MysqlUser[] | null>(null);
  const [grants, setGrants] = useState<{ user: MysqlUser; lines: string[] } | null>(null);
  const [dialog, setDialog] = useState<{ kind: Kind; user?: MysqlUser } | null>(null);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const load = useCallback(() => client.users(connection.id)
    .then((value) => { setUsers(value); setError(''); })
    .catch((failure) => setError(errorMessage(failure))), [client, connection.id]);
  useEffect(() => { void load(); }, [load]);

  async function show(user: MysqlUser) {
    setError('');
    try {
      setGrants({ user, lines: await client.grants(connection.id, { user: user.user, host: user.host }) });
    } catch (failure) {
      setGrants(null);
      setError(errorMessage(failure));
    }
  }

  return <section aria-label="Usuarios del servidor">
    <div className="db-operation-bar">
      <button type="button" onClick={() => setDialog({ kind: 'create' })}>Crear usuario</button>
      <button type="button" onClick={() => void load()}>Actualizar usuarios</button>
    </div>
    {error && <p role="alert" className="db-error">{error}</p>}
    {notice && <p role="status" className="db-notice">{notice}</p>}
    {!users && !error && <p role="status" className="db-empty">Cargando usuarios…</p>}
    {users && <div className="db-table-scroll"><table className="db-table">
      <thead><tr><th>Usuario</th><th>Equipo</th><th>Acciones</th></tr></thead>
      <tbody>{users.map((user) => {
        const locked = user.current || user.protected;
        const label = `${user.user || '(anónimo)'}@${user.host}`;
        return <tr key={label}>
          <td>{user.user || '(anónimo)'}{user.current && <small> · esta conexión</small>}{user.protected && <small> · interna</small>}</td>
          <td>{user.host}</td>
          <td className="mysql-actions">
            <button type="button" aria-label={`Ver privilegios de ${label}`} onClick={() => void show(user)}>Ver privilegios</button>
            {!locked && user.user && <>
              {(['grant', 'revoke', 'setPassword', 'drop'] as const).map((kind) =>
                <button type="button" key={kind} aria-label={`${titles[kind]} de ${label}`}
                  disabled={(kind === 'grant' || kind === 'revoke') && databases.length === 0}
                  onClick={() => setDialog({ kind, user })}>{({ grant: 'Conceder', revoke: 'Revocar', setPassword: 'Contraseña', drop: 'Eliminar' })[kind]}</button>)}
            </>}
          </td>
        </tr>;
      })}</tbody>
    </table></div>}
    {grants && <div className="mysql-grants"><h3>Privilegios de {grants.user.user}@{grants.user.host}</h3>
      <ul>{grants.lines.map((line) => <li key={line}><code>{line}</code></li>)}</ul></div>}
    {dialog && <UserDialog client={client} connection={connection} kind={dialog.kind} user={dialog.user} databases={databases}
      close={() => setDialog(null)} done={(message) => { setDialog(null); setGrants(null); setNotice(message); void load(); }} />}
  </section>;
}

type View = 'processes' | 'variables' | 'status';

function ServerPanel({ client, connection }: { client: MysqlClient; connection: MysqlConnection }) {
  const [server, setServer] = useState<MysqlServer | null>(null);
  const [view, setView] = useState<View>('processes');
  const [filter, setFilter] = useState('');
  const [kill, setKill] = useState<string | null>(null);
  const [confirmation, setConfirmation] = useState('');
  const [error, setError] = useState('');
  const load = useCallback(() => client.server(connection.id)
    .then((value) => { setServer(value); setError(''); })
    .catch((failure) => setError(errorMessage(failure))), [client, connection.id]);
  useEffect(() => { void load(); }, [load]);
  const needle = filter.trim().toLowerCase();
  const pairs = view === 'processes' ? [] : (server?.[view] ?? []).filter(([name]) => name.toLowerCase().includes(needle));

  return <section aria-label="Estado del servidor">
    <div className="db-operation-bar">
      <label>Mostrar <select value={view} onChange={(event) => setView(event.target.value as View)}>
        <option value="processes">Procesos</option><option value="variables">Variables</option><option value="status">Estado</option>
      </select></label>
      {view !== 'processes' && <label>Filtrar por nombre <input value={filter} onChange={(event) => setFilter(event.target.value)} /></label>}
      <button type="button" onClick={() => void load()}>Actualizar servidor</button>
    </div>
    {error && <p role="alert" className="db-error">{error}</p>}
    {!server && !error && <p role="status" className="db-empty">Consultando el servidor…</p>}
    {server && view === 'processes' && <div className="db-table-scroll"><table className="db-table">
      <thead><tr><th>ID</th><th>Usuario</th><th>Base</th><th>Comando</th><th>Segundos</th><th>Consulta</th><th>Acciones</th></tr></thead>
      <tbody>{server.processes.map((process) => <tr key={process.id}>
        <td>{process.id}</td><td>{process.user}</td><td>{process.database ?? '—'}</td>
        <td>{process.command}</td><td>{process.seconds}</td><td><code>{process.query ?? '—'}</code></td>
        <td>{!process.own && <button type="button" aria-label={`Terminar proceso ${process.id}`}
          onClick={() => { setKill(process.id); setConfirmation(''); }}>Terminar</button>}</td>
      </tr>)}</tbody>
    </table></div>}
    {server && view !== 'processes' && <div className="db-table-scroll"><table className="db-table">
      <thead><tr><th>Nombre</th><th>Valor</th></tr></thead>
      <tbody>{pairs.map(([name, value]) => <tr key={name}><td>{name}</td><td><code>{value}</code></td></tr>)}</tbody>
    </table></div>}
    {kill && <Modal title="Terminar proceso" onClose={() => setKill(null)}>
      <form onSubmit={async (event) => {
        event.preventDefault();
        if (confirmation !== kill) return;
        try {
          await client.kill(connection.id, kill, confirmation);
          setKill(null);
          await load();
        } catch (failure) {
          setKill(null);
          setError(errorMessage(failure));
        }
      }}>
        <p className="db-help">Se cierra la conexión {kill} en {connection.name}; su transacción abierta se revierte.</p>
        <label className="db-confirm-input">Escribe {kill} para confirmar
          <input aria-label="Confirmación de proceso" value={confirmation} autoComplete="off"
            onChange={(event) => setConfirmation(event.target.value)} /></label>
        <div className="db-form-actions">
          <button type="button" onClick={() => setKill(null)}>Cancelar</button>
          <button className="db-danger" disabled={confirmation !== kill}>Terminar proceso</button>
        </div>
      </form>
    </Modal>}
  </section>;
}

export function MysqlAdmin({ client, connection, databases }: { client: MysqlClient; connection: MysqlConnection; databases: string[] }) {
  const [section, setSection] = useState<'users' | 'server'>('users');
  const writable = databases.filter((name) => !isSystemDatabase(name));
  return <div className="mysql-admin">
    <div className="db-tabs mysql-tabs" aria-label="Secciones de administración">
      <button type="button" aria-pressed={section === 'users'} onClick={() => setSection('users')}>Usuarios y privilegios</button>
      <button type="button" aria-pressed={section === 'server'} onClick={() => setSection('server')}>Procesos y variables</button>
    </div>
    {section === 'users' ? <Users client={client} connection={connection} databases={writable} />
      : <ServerPanel client={client} connection={connection} />}
  </div>;
}

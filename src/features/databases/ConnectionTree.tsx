import { useState } from 'react';
import { ChevronDown, ChevronRight, Database, MoreHorizontal, Table2 } from 'lucide-react';
import type { ConnectionInfo, ConnectionProfile, ServerCatalog, TableInfo } from './types';
import { Action } from './Controls';
import { useContextMenu } from './ContextMenu';
import type { MenuItem } from './ContextMenu';
export type TableAction = 'data' | 'structure' | 'sql' | 'insert' | 'import' | 'export' | 'operations' | 'rename' | 'truncate' | 'drop';
export function tableMenuItems(table: TableInfo, busy: boolean, onAction: (action: TableAction, table: TableInfo) => void): MenuItem[] {
  const ordinary = ['r', 'p'].includes(table.kind);
  return [
    { label: 'Examinar datos', action: () => onAction('data', table), disabled: busy },
    { label: 'Ver estructura', action: () => onAction('structure', table), disabled: busy },
    { label: 'Consulta SELECT', action: () => onAction('sql', table), disabled: busy },
    { label: 'Insertar registro', action: () => onAction('insert', table), disabled: busy || !ordinary },
    { label: 'Importar CSV…', action: () => onAction('import', table), disabled: busy || !ordinary },
    { label: 'Exportar CSV…', action: () => onAction('export', table), disabled: busy },
    { label: 'Operaciones…', action: () => onAction('operations', table), disabled: busy },
    { label: 'Renombrar…', action: () => onAction('rename', table), disabled: busy },
    { label: 'Vaciar tabla…', action: () => onAction('truncate', table), disabled: busy || !ordinary, danger: true },
    { label: `Eliminar ${ordinary ? 'tabla' : 'vista'}…`, action: () => onAction('drop', table), disabled: busy, danger: true },
  ];
}
export function ConnectionTree({ sessions, connection, table, query, busy, profiles, profileErrors, profilesUnread, onEditProfile, onReconnect, onForget, onDatabase, onDatabaseSummary, onChooseConnection, onRemoveConnection, onChooseTable, onTableAction }: {
  sessions: { info: ConnectionInfo; tables: TableInfo[]; server?:ServerCatalog }[]; connection: string | null; table: TableInfo | null; query: string; busy: boolean;
  profileErrors:Record<string,string>;onEditProfile(profile:ConnectionProfile):void;
  profiles:ConnectionProfile[];profilesUnread:boolean;onReconnect(profile:ConnectionProfile):void;onForget(profile:ConnectionProfile):void;onDatabase(name:string):void;onDatabaseSummary(operations?:boolean):void;
  onChooseConnection(id: string): void; onRemoveConnection(id: string): void; onChooseTable(table: TableInfo): void; onTableAction(action: TableAction, table: TableInfo): void;
}) {
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const menu = useContextMenu();
  const [search,setSearch]=useState('');
  const [collapsedSchemas,setCollapsedSchemas]=useState<Set<string>>(new Set());
  return <aside className="db-connections"><div className="db-pane-heading"><h2>Conexiones</h2><Database size={17} /></div>
    <label className="db-table-search">Buscar tablas<input type="search" aria-label="Buscar tablas de la conexión" placeholder="Nombre o esquema…" value={search} onChange={event=>setSearch(event.target.value)}/></label>
    {profiles.filter(profile=>!sessions.some(s=>s.info.host===profile.host&&s.info.port===profile.port&&s.info.database===profile.database&&s.info.user===profile.user)).map(profile=><div className="db-saved-connection" key={profile.id}><Action tip="Reconectar usando las credenciales guardadas en el almacén seguro" disabled={busy} onClick={()=>onReconnect(profile)}>{profile.name}<small>{profile.host}:{profile.port} / {profile.database}</small></Action><Action tip="Actualizar datos o contraseña de esta conexión" aria-label={`Editar conexión guardada ${profile.name}`} disabled={busy} onClick={()=>onEditProfile(profile)}>✎</Action><Action tip="Eliminar el perfil guardado sin borrar la base" aria-label={`Eliminar conexión guardada ${profile.name}`} disabled={busy} onClick={()=>onForget(profile)}>×</Action>{profileErrors[profile.id]&&<p role="alert" className="db-error">{profileErrors[profile.id]}</p>}</div>)}
    {!sessions.length && <p className="db-empty">{profiles.length?'No hay sesiones activas':profilesUnread?'No se pudieron leer las conexiones guardadas':'No hay conexiones'}</p>}
    {sessions.map(session => {
      const tables = session.tables.filter(item => [query,search].every(term=>`${item.schema}.${item.name}`.toLocaleLowerCase().includes(term.toLocaleLowerCase().trim())));
      const expanded = !collapsed.has(session.info.id);
      const connectionItems = [{ label: 'Eliminar conexión…', action: () => onRemoveConnection(session.info.id), disabled: busy, danger: true }];
      return <div key={session.info.id} className="db-connection" onContextMenu={event => menu.open(event, `Acciones de la conexión ${session.info.name}`, connectionItems, true)}>
        <div className="db-session-heading"><Action tip={`Abrir ${session.info.database} en ${session.info.host}:${session.info.port}`} disabled={busy} aria-pressed={connection === session.info.id} onClick={() => onChooseConnection(session.info.id)}><Database size={16} /><span>{session.info.name}<small>{session.info.host}:{session.info.port} / {session.info.database}</small></span></Action>
          <Action className="db-menu-trigger" aria-label={`Acciones de la conexión ${session.info.name}`} aria-haspopup="menu" tip="Eliminar esta conexión de Kubo sin borrar la base" disabled={busy} onClick={event => menu.open(event, `Acciones de la conexión ${session.info.name}`, connectionItems)}><MoreHorizontal size={17} /></Action></div>
        {profiles.filter(p=>p.host===session.info.host&&p.port===session.info.port&&p.database===session.info.database&&p.user===session.info.user&&profileErrors[p.id]).map(p=><p key={p.id} role="alert" className="db-error">{profileErrors[p.id]}</p>)}
        {connection === session.info.id && <div className="db-tree">
          <small className="db-tree-label">Bases de datos</small>
          <div className="db-tree-row" onContextMenu={event=>menu.open(event,`Acciones de la base ${session.info.database}`,[{label:'Resumen de base de datos',action:()=>onDatabaseSummary(),disabled:busy},{label:'Operaciones de base de datos…',action:()=>onDatabaseSummary(true),disabled:busy}],true)}><button className="db-tree-title" aria-expanded={expanded} aria-controls={`db-tree-${session.info.id}`} disabled={busy} onClick={() => setCollapsed(previous => { const next = new Set(previous); if (expanded) next.add(session.info.id); else next.delete(session.info.id); return next; })}>{expanded ? <ChevronDown size={14} /> : <ChevronRight size={14} />}{session.info.database}</button><Action className="db-menu-trigger" aria-label={`Acciones de la base ${session.info.database}`} tip="Volver a las acciones de toda la base" aria-haspopup="menu" disabled={busy} onClick={event=>menu.open(event,`Acciones de la base ${session.info.database}`,[{label:'Resumen de base de datos',action:()=>onDatabaseSummary(),disabled:busy},{label:'Operaciones de base de datos…',action:()=>onDatabaseSummary(true),disabled:busy}])}><MoreHorizontal size={15}/></Action></div>
          <div id={`db-tree-${session.info.id}`} hidden={!expanded}>
            {Array.from(new Set([...(session.server?.schemas??[]),...session.tables.map(t=>t.schema)])).filter(schema=>!search.trim()&&!query.trim()||tables.some(t=>t.schema===schema)).sort().map(schema=>{
              const key=JSON.stringify([session.info.id,schema]);const open=!collapsedSchemas.has(key)||Boolean(search.trim()||query.trim());
              return <div className="db-schema" key={schema}><button aria-label={`Esquema ${schema}`} aria-expanded={open} disabled={busy} onClick={()=>setCollapsedSchemas(previous=>{const next=new Set(previous);if(open)next.add(key);else next.delete(key);return next;})}>{open?<ChevronDown size={12}/>:<ChevronRight size={12}/>}<span>{schema}</span></button>
              <div hidden={!open}>{tables.filter(item=>item.schema===schema).map(item=><div className="db-tree-row" key={item.name} onContextMenu={event=>menu.open(event,`Acciones de ${item.schema}.${item.name}`,tableMenuItems(item,busy,onTableAction),true)}><Action tip={`Abrir ${item.schema}.${item.name}`} aria-label={`${item.schema}.${item.name}`} aria-pressed={table?.schema===item.schema&&table.name===item.name} disabled={busy} onClick={()=>onChooseTable(item)}><Table2 size={14}/><span>{item.name}</span></Action><Action className="db-menu-trigger" tip="Acciones de tabla" aria-label={`Acciones de ${item.schema}.${item.name}`} aria-haspopup="menu" disabled={busy} onClick={event=>menu.open(event,`Acciones de ${item.schema}.${item.name}`,tableMenuItems(item,busy,onTableAction))}><MoreHorizontal size={15}/></Action></div>)}{!session.tables.some(t=>t.schema===schema)&&<p className="db-empty">Esquema vacío</p>}</div></div>;
            })}
            {!tables.length && !busy && <p className="db-empty">{query.trim()||search.trim() ? 'No hay tablas que coincidan' : 'No hay tablas visibles'}</p>}
          </div>
          {session.server?.databases.filter(db=>db.name!==session.info.database).map(db=><Action key={db.name} aria-label={`Abrir base ${db.name}`} tip={db.connectable?`Conectar a ${db.name}`:'Tu usuario no tiene permiso CONNECT'} disabled={busy||!db.connectable} onClick={()=>onDatabase(db.name)}><Database size={13}/><span>{db.name}</span></Action>)}
        </div>}

      </div>;
    })}{menu.popup}</aside>;
}

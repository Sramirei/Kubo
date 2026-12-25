import {SERVICE_CONNECTION_EVENT,takeServiceConnection} from '../services/types';
import type {ServiceConfig} from '../services/types';
import { useCallback, useEffect, useRef, useState } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import { useDatabaseCloseGuard } from './CloseCoordinator';
import { Copy, MoreHorizontal, Pencil, Plus, RefreshCw, Trash2, Unplug } from 'lucide-react';
import type { ConnectionInfo, ConnectionProfile, ServerCatalog, DatabaseOperationInput, DataPage, DataRow, DatabaseClient, TableInfo, TableOperationInput } from './types';
import { databaseClient, databaseBackupClient, databaseAdminClient, errorMessage, qualifiedName } from './client';
import { Action, Modal } from './Controls';
import type { DatabaseEngine } from './engineTypes';
import { ConnectionDialog } from './ConnectionDialog';
import { ConnectionTree, tableMenuItems } from './ConnectionTree';
import type { TableAction } from './ConnectionTree';
import { useContextMenu } from './ContextMenu';
import { DataGrid } from './DataGrid';
import { RecordEditor } from './RecordEditor';
import { SqlEditor } from './SqlEditor';
import { AdministrationPanel } from './AdministrationPanel';
import { BackupPanel } from './BackupPanel';
import type { BackupClient } from './BackupPanel';
import { TransferPanel } from './TransferPanel';
import { TableOperations } from './TableOperations';
import { StructureEditor, StructureCreator } from './StructureEditor';
import type { StructureInput } from './StructureEditor';
import { DatabaseOperations } from './DatabaseOperations';
import { ConfirmationDialog } from './ConfirmationDialog';
import type { Confirmation } from './ConfirmationDialog';
import {AgentDrafts} from '../agents/AgentDrafts';
import './databases.css';

type Editor = { id: number; row: DataRow | null; mode: 'insert' | 'update' | 'duplicate' };
type Tab = 'Administración' | 'Respaldos' | 'Datos' | 'Estructura' | 'SQL' | 'Insertar' | 'Importar' | 'Exportar' | 'Operaciones';
type WorkspaceSession = { info: ConnectionInfo; tables: TableInfo[]; server?:ServerCatalog; transactionOpen: boolean; sql: string; sqlVersion: number };
const defaultSql = 'SELECT current_database(), current_user;';
const sameTable = (a: TableInfo | null, b: TableInfo) => a?.schema === b.schema && a.name === b.name;
export function DatabaseWorkspace({ client = databaseClient, query, backups = databaseBackupClient, onEngineChange }: { client?: DatabaseClient; query: string; backups?: BackupClient; onEngineChange?(engine:DatabaseEngine):void }) {
  const [sessions, setSessions] = useState<WorkspaceSession[]>([]);
  const [connection, setConnection] = useState<string | null>(null);
  const [table, setTable] = useState<TableInfo | null>(null);
  const [page, setPage] = useState<DataPage | null>(null);
  const [tab, setTab] = useState<Tab>('Datos');
  const [profileErrors,setProfileErrors]=useState<Record<string,string>>({});
  const [profiles,setProfiles]=useState<ConnectionProfile[]>([]);
  const [profilesUnread,setProfilesUnread]=useState(false);
  const [reconnectProfile,setReconnectProfile]=useState<ConnectionProfile|undefined>();
  const [showCreator,setShowCreator]=useState(false);
  const [creatorSchema,setCreatorSchema]=useState('public');
  const [showConnect, setShowConnect] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [editor, setEditor] = useState<Editor | null>(null);
  const [selected, setSelected] = useState<DataRow | null>(null);
  const [deleting, setDeleting] = useState<DataRow | null>(null);
  const [sort, setSort] = useState<string | null>(null);
  const [descending, setDescending] = useState(false);
  const [filter, setFilter] = useState('');
  const [appliedFilter, setAppliedFilter] = useState('');
  const [history, setHistory] = useState<number[]>([]);
  const editorSequence = useRef(0);
  const openEditor = (row: DataRow | null, mode: Editor['mode']) => setEditor({ id: ++editorSequence.current, row, mode });
  const epoch = useRef(0);
  const profileRevision=useRef(0);
  const catalogRequests = useRef(new Map<string, number>());
  const operation = useRef(false);
  const current = sessions.find(session => session.info.id === connection);
  const [confirmation, setConfirmation] = useState<Confirmation | null>(null);
  const pendingConfirmation = useRef<Confirmation | null>(null);
  const confirm = useCallback((message: string, required?: string) => new Promise<boolean>(resolve => {
    pendingConfirmation.current?.resolve(false);
    const value = { message, required, resolve };
    pendingConfirmation.current = value;
    setConfirmation(value);
  }), [setConfirmation]);
  const openConnection = useCallback(async (profile?:ConnectionProfile) => {
    if(busy || (editor && !await confirm('¿Descartar la edición pendiente de este registro?')))return;
    setEditor(null);if(tab==='Insertar')setTab('Datos');setReconnectProfile(profile);setShowConnect(true);
  },[busy,editor,tab,confirm]);
  useEffect(()=>{const open=(event:Event)=>{const c=(event as CustomEvent<ServiceConfig>).detail;if(c?.kind!=='postgres')return;takeServiceConnection('postgres');void openConnection({id:c.id,name:c.name,host:'127.0.0.1',port:c.port,user:c.user,database:'postgres'});};window.addEventListener(SERVICE_CONNECTION_EVENT,open);return()=>window.removeEventListener(SERVICE_CONNECTION_EVENT,open);},[openConnection]);
  const tableMenu = useContextMenu();
  useDatabaseCloseGuard({label:'PostgreSQL',busy,dirty:editor!==null||sessions.some(session=>session.sql.trim()!==defaultSql),transactionOpen:sessions.some(session=>session.transactionOpen)},async()=>{
    for(const session of sessions)await client.disconnect(session.info.id);
  });
  const confirmDiscard = async () => !editor || await confirm('¿Descartar la edición pendiente de este registro?');
  const confirmSqlReplacement = async (statement: string) => !current || !current.sql.trim() || current.sql.trim() === defaultSql || current.sql === statement || await confirm('Se reemplazará el borrador SQL de esta conexión por una nueva sentencia. ¿Continuar?');
  const updateSession = (id: string, update: Partial<WorkspaceSession>) => setSessions(items => items.map(session => session.info.id === id ? { ...session, ...update } : session));
  useEffect(()=>{
    if(client===databaseClient&&!isTauri())return;
    let disposed=false;const revision=profileRevision.current;
    void (async()=>{
      let stored:ConnectionProfile[];
      try{stored=await client.profiles();}catch(error){if(!disposed&&revision===profileRevision.current){setError(errorMessage(error));setProfilesUnread(true);}return;}
      if(disposed||revision!==profileRevision.current)return;
      setProfiles(stored);
      if(!stored.some(profile=>profile.autoConnect))return;
      setBusy(true);
      for(const profile of stored.filter(profile=>profile.autoConnect)){
        if(disposed)break;
        try{
          const info=await client.reconnectProfile(profile.id);
          if(disposed)break;
          setSessions(items=>items.some(s=>s.info.id===info.id)?items:[...items,{info,tables:[],transactionOpen:false,sql:defaultSql,sqlVersion:0}]);
          setConnection(previous=>previous??info.id);
          try{
            const tables=await client.catalog(info.id);const server=await client.serverCatalog(info.id);
            if(!disposed)setSessions(items=>items.map(s=>s.info.id===info.id?{...s,tables,server}:s));
          }catch(error){if(!disposed)setProfileErrors(items=>({...items,[profile.id]:`Conectado; no se pudo leer el catálogo. ${errorMessage(error)}`}));}
        }catch(error){if(!disposed)setProfileErrors(items=>({...items,[profile.id]:errorMessage(error)}));}
      }
      if(!disposed)setBusy(false);
    })();
    return()=>{disposed=true;};
  },[client]);
  const matchingProfile=(info:ConnectionInfo)=>profiles.find(p=>p.host===info.host&&p.port===info.port&&p.database===info.database&&p.user===info.user);
  async function remember(info:ConnectionInfo, id?:string) {
    ++profileRevision.current;
    const profileId=id??crypto.randomUUID();
    try {setProfiles(await client.rememberConnection(info.id,profileId));setProfilesUnread(false);setProfileErrors(items=>{const next={...items};delete next[profileId];return next;});}catch(error){setError(`Conectado, pero no se pudo guardar la contraseña para reconectar. ${errorMessage(error)}`);}
  }
  async function loadCatalog(id: string) {
    const request = (catalogRequests.current.get(id) ?? 0) + 1;
    catalogRequests.current.set(id, request);
    const tables = await client.catalog(id);
    const server = await client.serverCatalog(id);
    if (catalogRequests.current.get(id) === request) updateSession(id, { tables, server });
    return tables;
  }
  async function connected(info: ConnectionInfo, persist=false) {
    setSessions(items => items.some(s=>s.info.id===info.id)?items:[...items, { info, tables: [], transactionOpen: false, sql: defaultSql, sqlVersion: 0 }]);
    setConnection(info.id); setShowConnect(false); setTable(null); setPage(null); setSelected(null); setEditor(null); setError(''); setNotice(''); setTab('Datos'); ++epoch.current; setBusy(true);
    if(persist)await remember(info,reconnectProfile?.id??matchingProfile(info)?.id);
    setReconnectProfile(undefined);
    try { await loadCatalog(info.id); } catch (error) { setError(errorMessage(error)); } finally { setBusy(false); }
  }
  async function loadTable(next: TableInfo, offset = 0, options?: { sort: string | null; descending: boolean; filter: string }, id = connection) {
    if (!id || operation.current) return;
    operation.current = true; const request = ++epoch.current; setBusy(true); setError(''); setPage(null); setSelected(null);
    try {
      const data = await client.read({ connectionId: id, table: next, offset, sort: options ? options.sort : sort, descending: options?.descending ?? descending, filter: options?.filter ?? appliedFilter });
      if (epoch.current === request) { setPage(data); return data; }
    } catch (error) { if (epoch.current === request) setError(errorMessage(error)); }
    finally { operation.current = false; if (epoch.current === request) setBusy(false); }
  }
  async function chooseTable(next: TableInfo, view: Tab = 'Datos') {
    if (busy || !await confirmDiscard()) return;
    if (view === 'SQL' && !await confirmSqlReplacement(`SELECT * FROM ${qualifiedName(next)}\nLIMIT 100;`)) return;
    ++epoch.current;
    setEditor(null); setSelected(null); setDeleting(null); setNotice(''); setTable(next); setPage(null); setSort(null); setDescending(false); setFilter(''); setAppliedFilter(''); setHistory([]); setTab(view); setError('');
    if (view === 'SQL') {
      if (current) updateSession(current.info.id, { sql: `SELECT * FROM ${qualifiedName(next)}\nLIMIT 100;`, sqlVersion: current.sqlVersion + 1 });
    } else if (view === 'Datos' || view === 'Estructura' || view === 'Insertar') {
      const data = await loadTable(next, 0, { sort: null, descending: false, filter: '' });
      if (data && view === 'Insertar') openEditor(null, 'insert');
    }
  }
  async function selectConnection(id: string) {
    if (busy || id === connection || !await confirmDiscard()) return;
    ++epoch.current; setConnection(id); setTable(null); setPage(null); setSelected(null); setEditor(null); setDeleting(null); setError(''); setNotice(''); setTab('Datos'); setBusy(true);
    try { await loadCatalog(id); } catch (error) { setError(errorMessage(error)); } finally { setBusy(false); }
  }
  async function databaseSummary(operations=false) {
    if(busy||!await confirmDiscard())return;
    ++epoch.current;setTable(null);setPage(null);setSelected(null);setEditor(null);setDeleting(null);setTab(operations?'Operaciones':'Datos');setError('');setNotice('');
  }
  async function switchDatabase(database:string) {
    if(!current||busy||database===current.info.database||!await confirmDiscard())return;
    if((current.transactionOpen||current.sql.trim()!==defaultSql)&&!await confirm('Al cambiar de base se cerrará esta sesión. Se descartará el borrador SQL y se revertirá cualquier transacción sin confirmar. ¿Continuar?'))return;
    setBusy(true);setError('');
    let next:ConnectionInfo;
    try {next=await client.switchDatabase(current.info.id,database);}
    catch(error){setError(errorMessage(error));setBusy(false);return;}
    // The old session is closed only after the replacement connected successfully.
    try {await client.disconnect(current.info.id);}catch(error){await client.disconnect(next.id).catch(()=>{});setError(errorMessage(error));setBusy(false);return;}
    catalogRequests.current.delete(current.info.id);
    setSessions(items=>items.filter(s=>s.info.id!==current.info.id));
    const profile=matchingProfile(current.info);
    await connected(next,false);
    if(profile)await remember(next,profile.id);
  }
  async function reconnectSaved(profile:ConnectionProfile) {
    if(busy||!await confirmDiscard())return;
    if(!profile.autoConnect){setReconnectProfile(profile);setShowConnect(true);return;}
    setBusy(true);
    try{const info=await client.reconnectProfile(profile.id);setProfileErrors(items=>{const next={...items};delete next[profile.id];return next;});await connected(info,false);}
    catch(error){setProfileErrors(items=>({...items,[profile.id]:errorMessage(error)}));}
    finally{setBusy(false);}
  }
  async function forgetProfile(profile:ConnectionProfile) {
    if(busy||!await confirm(`¿Eliminar la conexión guardada «${profile.name}»? No se elimina la base de datos.`))return;
    ++profileRevision.current;setBusy(true);try {setProfiles(await client.removeProfile(profile.id));}catch(error){setError(errorMessage(error));}finally{setBusy(false);}
  }
  async function performDatabaseOperation(operationName:DatabaseOperationInput['operation'],newName?:string) {
    if(!current||busy||operation.current||!await confirmDiscard())return;
    const target=current.info;
    if(!await confirm(`${operationName==='drop'?'Eliminar':'Renombrar'} la base «${target.database}»${newName?` a «${newName}»`:''}. Afecta a TODOS sus esquemas y tablas. Se cerrarán las sesiones de Kubo de esta base y se revertirán sus transacciones sin confirmar.${operationName==='drop'?' Se perderán todos los datos de forma irreversible.':''} No se fuerza el cierre de otras aplicaciones.`,target.database))return;
    operation.current=true;setBusy(true);setError('');setNotice('');setEditor(null);
    try {
      const result=await client.databaseOperation({connectionId:target.id,database:target.database,operation:operationName,newName});
      for(const id of result.closedSessionIds)catalogRequests.current.delete(id);
      setSessions(items=>items.filter(s=>!result.closedSessionIds.includes(s.info.id)));
      if(result.closedSessionIds.includes(target.id)){++epoch.current;setConnection(null);setTable(null);setPage(null);setSelected(null);setDeleting(null);}
      if(result.error){setError(`${result.error}${result.closedSessionIds.length?' Las sesiones de Kubo se cerraron; vuelve a conectar.':''}`);return;}
      setNotice(operationName==='drop'?'Base de datos eliminada.':'Base de datos renombrada. Vuelve a conectar usando el nuevo nombre.');
      const affected=profiles.filter(p=>p.host===target.host&&p.port===target.port&&p.database===target.database);
      for(const profile of affected) {
        ++profileRevision.current;
        try {setProfiles(operationName==='drop'?await client.removeProfile(profile.id):await client.saveProfile({...profile,database:newName!}));}
        catch(error){setError(`La operación se completó, pero no se pudo actualizar el perfil guardado. ${errorMessage(error)}`);}
      }
      if(!result.closedSessionIds.includes(target.id)){
        try{await loadCatalog(target.id);}catch(error){setError(`La operación se completó, pero no se pudo actualizar el catálogo. ${errorMessage(error)}`);}
      }
    }catch(error){setError(errorMessage(error));}
    finally{operation.current=false;setBusy(false);}
  }
  async function refresh() {
    if (!connection || busy || !await confirmDiscard()) return;
    setEditor(null); setNotice(''); setError(''); setBusy(true);
    try { await loadCatalog(connection); } catch (error) { setError(errorMessage(error)); } finally { setBusy(false); }
    if (table && ['Datos', 'Estructura', 'Insertar'].includes(tab)) {
      const data = await loadTable(table, page?.offset ?? 0);
      if (data && tab === 'Insertar') openEditor(null, 'insert');
    }
  }
  async function save(values: Record<string, string | null>) {
    if (!table || !connection || !editor || operation.current) return;
    operation.current = true; setBusy(true); setError(''); setNotice('');
    try { await client.mutate({ connectionId: connection, table, action: editor.mode === 'update' ? 'update' : 'insert', values, identity: editor.mode === 'update' ? editor.row?.identity ?? null : null }); setEditor(null); setTab('Datos'); setNotice('Registro guardado.'); }
    catch (error) { setError(errorMessage(error)); return; }
    finally { operation.current = false; setBusy(false); }
    await loadTable(table, page?.offset ?? 0);
  }
  async function remove() {
    if (!table || !connection || !deleting || operation.current) return;
    operation.current = true; setBusy(true); setError('');
    try { await client.mutate({ connectionId: connection, table, action: 'delete', values: {}, identity: deleting.identity }); setDeleting(null); setNotice('Registro eliminado.'); }
    catch (error) { setError(errorMessage(error)); return; }
    finally { operation.current = false; setBusy(false); }
    await loadTable(table, page?.offset ?? 0);
  }
  async function editRow(row: DataRow, mode: Editor['mode']) {
    if (busy || !await confirmDiscard()) return;
    setSelected(row); setNotice(''); openEditor(row, mode);
  }
  async function deleteRow(row: DataRow) {
    if (busy || !await confirmDiscard()) return;
    setEditor(null); setSelected(row); setDeleting(row); setError(''); setNotice('');
  }
  async function selectRow(row: DataRow) {
    if (busy || selected === row || !await confirmDiscard()) return;
    setEditor(null); setSelected(row);
  }
  async function openSql(statement?: string) {
    if (busy || !await confirmDiscard()) return;
    if (statement && !await confirmSqlReplacement(statement)) return;
    setEditor(null); setTab('SQL');
    if (statement && current) updateSession(current.info.id, { sql: statement, sqlVersion: current.sqlVersion + 1 });
  }
  async function openTab(next: Tab) {
    if (busy || !await confirmDiscard()) return;
    setEditor(null); setNotice(''); setTab(next);
    if (table && ['Datos', 'Estructura', 'Insertar'].includes(next)) {
      const data = page ?? await loadTable(table);
      if (next === 'Insertar' && data) openEditor(null, 'insert');
    }
  }
  async function removeConnection(id: string, forget=true) {
    const target = sessions.find(session => session.info.id === id);
    if (!target || busy) return;
    if (!await confirm(`¿${forget?'Eliminar':'Desconectar'} la conexión «${target.info.name}» de Kubo? ${forget?'Se quitará también su perfil guardado.':'El perfil guardado se conservará para reconectar.'} No se elimina la base de datos ni sus registros.${target.transactionOpen ? ' Su transacción SQL abierta se revertirá al desconectar.' : ''}${connection === id && editor ? ' Se descartará la edición pendiente.' : ''}`)) return;
    setBusy(true); setError('');
    if (connection === id) ++epoch.current;
    catalogRequests.current.set(id, (catalogRequests.current.get(id) ?? 0) + 1);
    try {
      await client.disconnect(id);
      const profile=matchingProfile(target.info);
      if(profile&&forget){++profileRevision.current;try{setProfiles(await client.removeProfile(profile.id));}catch(error){setError(`Sesión cerrada, pero no se pudo eliminar el perfil guardado. ${errorMessage(error)}`);}}
      catalogRequests.current.delete(id); setSessions(items => items.filter(session => session.info.id !== id));
      if (connection === id) { setConnection(null); setTable(null); setPage(null); setSelected(null); setEditor(null); setDeleting(null); ++epoch.current; }
    } catch (error) { setError(errorMessage(error)); } finally { setBusy(false); }
  }
  async function structureMutation(input:StructureInput) {
    if(busy||operation.current)throw new Error('Espera a que termine la operación actual.');
    operation.current=true;setBusy(true);setError('');
    try{await client.structureOperation(input);setPage(null);setSelected(null);}
    finally{operation.current=false;setBusy(false);}
  }
  async function openCreator() {
    if(busy||!current||!await confirmDiscard())return;
    setEditor(null);if(tab==='Insertar')setTab('Datos');setCreatorSchema(table?.schema??current.server?.schemas[0]??'public');setShowCreator(true);
  }
  async function performOperation(target: TableInfo, operationName: TableOperationInput['operation'], newName?: string) {
    if (!current || busy || operation.current || !await confirmDiscard()) return;
    const name = `${target.schema}.${target.name}`;
    const message = operationName === 'rename' ? `¿Renombrar ${current.info.database} / ${name} a ${newName}?` : operationName === 'truncate' ? `¿Vaciar ${current.info.database} / ${name}? Se eliminarán todos sus registros, incluidas sus particiones o tablas heredadas si existen, sin reiniciar secuencias. No se usa CASCADE.` : `¿Eliminar ${current.info.database} / ${name} y sus datos? No se eliminarán otros objetos mediante CASCADE.`;
    if (!await confirm(`${message} Se confirma aparte de las transacciones del editor SQL.`, operationName === 'rename' ? undefined : name)) return;
    operation.current = true; setBusy(true); setError(''); setNotice(''); setEditor(null);
    if (tab === 'Insertar') setTab('Datos');
    let reload: TableInfo | null = null;
    const origin = current.info.id; const generation = epoch.current;
    try {
      await client.tableOperation({ connectionId: origin, table: target, operation: operationName, newName });
      // The operation has committed: reconcile before refreshing, which can fail separately.
      if (epoch.current !== generation) {
        await loadCatalog(origin);
        return;
      }
      if (sameTable(table, target)) {
        setPage(null); setSelected(null);
        if (operationName === 'drop') { setTable(null); setTab('Datos'); }
        else { reload = operationName === 'rename' ? { ...target, name: newName! } : target; setTable(reload); }
      }
      setNotice(operationName === 'drop' ? 'Objeto eliminado.' : operationName === 'truncate' ? 'Tabla vaciada.' : 'Objeto renombrado.');
      updateSession(origin, { tables: current.tables.flatMap(item => sameTable(item, target) ? operationName === 'drop' ? [] : [{ ...item, name: operationName === 'rename' ? newName! : item.name }] : [item]) });
      try { await loadCatalog(origin); } catch (error) { setError(`La operación se completó, pero no se pudo actualizar el listado. ${errorMessage(error)}`); }
    } catch (error) { setError(errorMessage(error)); }
    finally { operation.current = false; setBusy(false); }
    if (reload && epoch.current === generation && ['Datos', 'Estructura', 'Insertar'].includes(tab)) {
      setTab(tab === 'Insertar' ? 'Datos' : tab); setHistory([]);
      await loadTable(reload, 0);
    }
  }
  function tableAction(action: TableAction, target: TableInfo) {
    if (action === 'truncate' || action === 'drop') { void performOperation(target, action); return; }
    const view: Tab = ({ data: 'Datos', structure: 'Estructura', sql: 'SQL', insert: 'Insertar', import: 'Importar', export: 'Exportar', operations: 'Operaciones', rename: 'Operaciones' } as const)[action];
    void chooseTable(target, view);
  }
  const canInsert = table !== null && ['r', 'p'].includes(table.kind);
  const selectedComplete = selected !== null && !selected.cells.some(cell => cell.truncated);
  const editableSelection = Boolean(page?.editable && selectedComplete);
  const editorPane = editor && page && table ? <RecordEditor key={`${editor.id}:${JSON.stringify([table.schema, table.name])}`} columns={page.columns} row={editor.row} mode={editor.mode} busy={busy} onSave={save} onClose={async () => { if (await confirmDiscard()) { setEditor(null); if (tab === 'Insertar') setTab('Datos'); } }} /> : null;
  return <section className="db-workspace" aria-label="Administrador de bases de datos">
    <div className="db-workspace-actions"><Action tip="Conectar a una base PostgreSQL existente" className="db-primary" disabled={busy} onClick={() => void openConnection()}><Plus size={15} />Nueva conexión</Action></div>
    <AgentDrafts client={client} blocked={busy} onBusy={setBusy} onTransaction={(id,open)=>updateSession(id,{transactionOpen:open})} onChanged={id=>{setPage(null);setSelected(null);void loadCatalog(id).catch(error=>setError(errorMessage(error)));}} confirm={message=>confirm(message)}/>
    <div className="db-layout"><ConnectionTree profiles={profiles} profilesUnread={profilesUnread} profileErrors={profileErrors} onReconnect={profile=>void reconnectSaved(profile)} onEditProfile={profile=>void openConnection(profile)} onForget={profile=>void forgetProfile(profile)} onDatabase={name=>void switchDatabase(name)} onDatabaseSummary={operations=>void databaseSummary(operations)} sessions={sessions} connection={connection} table={table} query={query} busy={busy} onChooseConnection={id => void selectConnection(id)} onRemoveConnection={id => void removeConnection(id)} onChooseTable={target => void chooseTable(target)} onTableAction={tableAction} />
      <div className="db-main">{!current ? <div className="db-welcome"><h2>{sessions.length ? 'Selecciona una conexión' : 'Conecta una base de datos'}</h2><p>{sessions.length ? 'Elige una conexión del panel lateral para explorar sus tablas.' : 'Añade una conexión con el usuario y los permisos que quieras utilizar.'}</p></div> : <>
        <div className="db-pane-heading"><div><h2><button className="db-breadcrumb" aria-label={`Resumen de la base ${current.info.database}`} disabled={busy} onClick={()=>void databaseSummary()}>{current.info.database}</button>{table ? ` / ${table.schema}.${table.name}` : ''}</h2><small>PostgreSQL {current.info.version} · {current.info.user}{current.transactionOpen ? ' · Transacción SQL abierta' : ''}</small></div><div className="db-operation-bar"><Action tip="Actualizar el listado y los datos de la tabla" disabled={busy} onClick={() => void refresh()} aria-label="Actualizar tablas"><RefreshCw size={15} />Actualizar</Action><Action tip="Cerrar la sesión conservando el perfil guardado y la base de datos" disabled={busy} onClick={() => void removeConnection(current.info.id,false)} aria-label="Desconectar"><Unplug size={15} />Desconectar</Action></div></div>
        <div className="db-tabs" role="tablist" aria-label="Vista de base de datos">{(['Datos', 'Estructura', 'SQL', 'Insertar', 'Importar', 'Exportar', 'Operaciones', 'Respaldos', 'Administración'] as const).map(name => <button key={name} role="tab" aria-selected={tab === name} disabled={busy || (!['SQL','Datos','Operaciones','Respaldos','Administración'].includes(name) && !table) || ((name === 'Insertar' || name === 'Importar') && !canInsert)} onClick={() => void openTab(name)}>{name}</button>)}<Action tip="Crear una tabla o un esquema con el asistente visual" disabled={busy} onClick={()=>void openCreator()}>Nueva tabla</Action></div>
        {table && <div className="db-table-actions"><Action aria-label="Acciones de tabla" tip="Menú de acciones sobre la tabla seleccionada" aria-haspopup="menu" disabled={busy} onClick={event => tableMenu.open(event, `Acciones de ${table.schema}.${table.name}`, tableMenuItems(table, busy, tableAction))}><MoreHorizontal size={16} />Acciones de tabla</Action></div>}
        {error && <p role="alert" className="db-error">{error}</p>}{notice && <p className="db-notice" role="status">{notice}</p>}{busy && tab !== 'Respaldos' && <p role="status" className="db-help">Procesando…</p>}
        <div hidden={tab !== 'SQL'}><SqlEditor confirmReplace={confirmSqlReplacement} key={`${connection}:${current.sqlVersion}`} client={client} blocked={busy} onBusy={setBusy} connectionId={current.info.id} database={`${current.info.name} / ${current.info.database}`} sql={current.sql} onSqlChange={value => updateSession(current.info.id, { sql: value })} onTransaction={open => updateSession(current.info.id, { transactionOpen: open })} onChanged={() => { setPage(null); setSelected(null); const generation = epoch.current; const request = loadCatalog(current.info.id); const catalogVersion = catalogRequests.current.get(current.info.id); void request.catch(error => { if (epoch.current === generation && catalogRequests.current.get(current.info.id) === catalogVersion) setError(errorMessage(error)); }); }} onSessionClosed={() => { catalogRequests.current.delete(current.info.id); setSessions(items => items.filter(session => session.info.id !== current.info.id)); setConnection(null); setPage(null); setTable(null); setSelected(null); setError('La sesión se cerró. Vuelve a conectar para continuar.'); }} /></div>
        {!table&&tab==='Datos'&&<section className="db-database-summary"><h2>Base de datos {current.info.database}</h2><p>{current.server?.schemas.length??0} esquemas · {current.tables.length} tablas y vistas</p><div className="db-operation-bar"><Action tip="Preparar la creación de una base en SQL para revisarla antes de ejecutar" disabled={busy} onClick={()=>void openSql('CREATE DATABASE "nueva_base";')}>Nueva base de datos</Action><Action tip="Administrar toda la base de datos" disabled={busy} onClick={()=>void openTab('Operaciones')}>Operaciones de base de datos</Action><Action tip="Crear un esquema con el asistente visual" disabled={busy} onClick={()=>void openCreator()}>Nuevo esquema</Action></div>{current.server?.schemas.map(schema=><div className="db-summary-schema" key={schema}><h3>{schema}</h3>{current.tables.filter(t=>t.schema===schema).map(t=><Action key={t.name} tip={`Examinar ${schema}.${t.name}`} disabled={busy} onClick={()=>void chooseTable(t)}>{t.name}</Action>)}{!current.tables.some(t=>t.schema===schema)&&<p className="db-help">Esquema vacío</p>}</div>)}</section>}
        {tab === 'Administración' && <AdministrationPanel id={current.info.id} client={databaseAdminClient} query={query} tables={current.tables} busy={busy} onBusy={setBusy} confirm={confirm} onSql={sql => void openSql(sql)} onTable={target => {const found=current.tables.find(t=>t.schema===target.schema&&t.name===target.name);if(found)void chooseTable(found,'Estructura');}} />}
        {tab === 'Respaldos' && <BackupPanel key={current.info.id} client={backups} connectionId={current.info.id} database={current.info.database} busy={busy} onBusy={setBusy} onRestored={() => loadCatalog(current.info.id).then(() => {})} />}
        {!table&&tab==='Operaciones'&&<DatabaseOperations key={current.info.database} database={current.info.database} busy={busy} onOperation={performDatabaseOperation}/>}

        {table && tab === 'Datos' && page && <>
          <div className="db-operation-bar"><Action tip="Crear un registro con los valores que introduzcas" disabled={busy || !canInsert} onClick={() => void openTab('Insertar')}><Plus size={14} />Insertar registro</Action><Action tip={editableSelection ? 'Editar el registro seleccionado' : 'Selecciona una fila completa de una tabla con clave primaria'} disabled={busy || !editableSelection} onClick={() => selected && void editRow(selected, 'update')}><Pencil size={14} />Editar seleccionado</Action><Action tip="Crear un registro a partir de la fila seleccionada" disabled={busy || !selectedComplete || !canInsert} onClick={() => selected && void editRow(selected, 'duplicate')}><Copy size={14} />Duplicar seleccionado</Action><Action tip="Eliminar la fila seleccionada después de confirmar" disabled={busy || !selected || !page.editable} onClick={() => selected && void deleteRow(selected)}><Trash2 size={14} />Eliminar seleccionado</Action></div>
          <form className="db-filter db-filter-bar" onSubmit={async event => { event.preventDefault(); if (!busy && await confirmDiscard()) { setEditor(null); setAppliedFilter(filter); setHistory([]); void loadTable(table, 0, { sort, descending, filter }); } }}><input aria-label="Filtrar valores" placeholder="Filtrar valores…" value={filter} maxLength={500} onChange={event => setFilter(event.target.value)} disabled={busy} /><button disabled={busy}>Aplicar filtro</button></form>
          <p className="db-help">Selecciona una fila para usar las acciones. También puedes hacer doble clic para editar o clic derecho para abrir el menú.</p>
          <div className={`db-data-area ${editor ? 'has-editor' : ''}`}><DataGrid page={page} busy={busy} selected={selected} canInsert={canInsert} onSelect={row => void selectRow(row)} onEdit={row => void editRow(row, 'update')} onDuplicate={row => void editRow(row, 'duplicate')} onDelete={row => void deleteRow(row)} onSort={async column => { if (busy || !await confirmDiscard()) return; const next = sort === column ? !descending : false; setSort(column); setDescending(next); setEditor(null); setHistory([]); void loadTable(table, 0, { sort: column, descending: next, filter: appliedFilter }); }} />{editorPane}</div>
          <div className="db-pagination"><span>{page.rows.length ? `${page.offset + 1}–${page.offset + page.rows.length}` : '0'} filas mostradas{sort ? ` · ${sort} ${descending ? '↓' : '↑'}` : ''}</span><Action tip="Página anterior" disabled={busy || !history.length} onClick={async () => { if (!await confirmDiscard()) return; setEditor(null); const previous = history.at(-1)!; setHistory(items => items.slice(0, -1)); void loadTable(table, previous); }}>Anterior</Action><Action tip="Página siguiente" disabled={busy || !page.hasMore} onClick={async () => { if (!await confirmDiscard()) return; setEditor(null); setHistory(items => [...items, page.offset]); void loadTable(table, page.offset + page.rows.length); }}>Siguiente</Action></div>
          {!page.editable && <p className="db-help">La edición y eliminación visual requieren una tabla con clave primaria. Puedes insertar en tablas normales y usar SQL para cambios explícitos.</p>}
        </>}
        {table && tab === 'Insertar' && page && <div className="db-insert-panel">{editorPane}</div>}
        {table&&tab==='Estructura'&&<><div className="db-operation-bar"><Action tip="Preparar una modificación avanzada para revisarla en SQL" disabled={busy} onClick={()=>void openSql(`ALTER TABLE ${qualifiedName(table)}\n  ADD COLUMN "nueva_columna" text;`)}>Modificar estructura</Action></div><StructureEditor table={table} tables={current.tables} connectionId={current.info.id} busy={busy} onDescribe={client.structureCatalog} onMutate={structureMutation} confirm={confirm} onChanged={()=>loadCatalog(current.info.id).then(()=>{})}/></>}
        {table && (tab === 'Importar' || tab === 'Exportar') && <TransferPanel key={`${connection}:${JSON.stringify(table)}:${tab}`} mode={tab} client={client} connectionId={current.info.id} table={table} busy={busy} onBusy={setBusy} confirm={confirm} onImported={async () => { setPage(null); setSelected(null); await loadCatalog(current.info.id); }} />}
        {table && tab === 'Operaciones' && <TableOperations key={JSON.stringify(table)} table={table} busy={busy} onOperation={(name, newName) => performOperation(table, name, newName)} />}
      </>}{notice&&!current&&<p role="status" className="db-notice">{notice}</p>}{error && !current && <p role="alert" className="db-error">{error}</p>}</div></div>
    {confirmation && <ConfirmationDialog value={confirmation} onClose={() => { pendingConfirmation.current = null; setConfirmation(null); }} />}
    {showCreator&&current&&<Modal title="Crear tabla o esquema" busy={busy} onClose={()=>setShowCreator(false)}><label className="db-confirm-input">Esquema de la nueva tabla<select value={creatorSchema} disabled={busy} onChange={event=>setCreatorSchema(event.target.value)}>{Array.from(new Set([creatorSchema,...(current.server?.schemas??[])])).map(name=><option key={name}>{name}</option>)}</select></label><StructureCreator connectionId={current.info.id} schema={creatorSchema} busy={busy} onMutate={structureMutation} onChanged={()=>loadCatalog(current.info.id).then(()=>{})}/></Modal>}
    {showConnect && <ConnectionDialog onEngineChange={onEngineChange} profile={reconnectProfile} client={client} onConnected={(info,persist) => void connected(info,persist)} onClose={() => setShowConnect(false)} />}
    {deleting && <Modal title="Eliminar registro" busy={busy} onClose={() => setDeleting(null)}><p>Se eliminará un registro de {current?.info.database} / {table?.schema}.{table?.name}. Esta operación se confirma inmediatamente.</p>{error && <p role="alert" className="db-error">{error}</p>}<div className="db-form-actions"><button disabled={busy} onClick={() => setDeleting(null)}>Cancelar</button><button className="db-danger" disabled={busy} onClick={() => void remove()}>Eliminar registro</button></div></Modal>}
    {tableMenu.popup}
  </section>;
}

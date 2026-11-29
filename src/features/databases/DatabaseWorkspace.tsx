import { useCallback, useEffect, useRef, useState } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ChevronDown, Database, KeyRound, Plus, RefreshCw, Table2, Unplug } from 'lucide-react';
import type { ConnectionInfo, DataPage, DataRow, DatabaseClient, TableInfo } from './types';
import { databaseClient, errorMessage, qualifiedName, quoteIdentifier } from './client';
import { Action, Modal } from './Controls';
import { ConnectionDialog } from './ConnectionDialog';
import { DataGrid } from './DataGrid';
import { RecordEditor } from './RecordEditor';
import { SqlEditor } from './SqlEditor';
import { ConfirmationDialog } from './ConfirmationDialog';
import type { Confirmation } from './ConfirmationDialog';
import './databases.css';

type Editor = { id:number; row: DataRow|null; mode:'insert'|'update'|'duplicate' };
type WorkspaceSession = { info:ConnectionInfo; tables:TableInfo[]; transactionOpen:boolean; sql:string; sqlVersion:number };
export function DatabaseWorkspace({ client=databaseClient, query }: {client?:DatabaseClient;query:string}) {
 const [sessions,setSessions]=useState<WorkspaceSession[]>([]);
 const [connection,setConnection]=useState<string|null>(null);const [table,setTable]=useState<TableInfo|null>(null);
 const [page,setPage]=useState<DataPage|null>(null);const [tab,setTab]=useState<'Datos'|'Estructura'|'SQL'>('Datos');
 const [showConnect,setShowConnect]=useState(false);const [busy,setBusy]=useState(false);const [error,setError]=useState('');const [notice,setNotice]=useState('');
 const [editor,setEditor]=useState<Editor|null>(null);const [deleting,setDeleting]=useState<DataRow|null>(null);
 const [sort,setSort]=useState<string|null>(null);const [descending,setDescending]=useState(false);const [filter,setFilter]=useState('');const [appliedFilter,setAppliedFilter]=useState('');

 const [history,setHistory]=useState<number[]>([]);
 const editorSequence=useRef(0);
 const openEditor=(row:DataRow|null,mode:Editor['mode'])=>setEditor({id:++editorSequence.current,row,mode});
 const epoch=useRef(0); const operation=useRef(false);
 const current=sessions.find(s=>s.info.id===connection);
 const [confirmation,setConfirmation]=useState<Confirmation|null>(null);
 const confirm=useCallback((message:string,required?:string)=>new Promise<boolean>(resolve=>setConfirmation({message,required,resolve})),[setConfirmation]);
 const closeState=useRef({sessions,editor,busy});
 useEffect(()=>{closeState.current={sessions,editor,busy};},[sessions,editor,busy]);
 useEffect(()=>{
  if(!isTauri())return;
  let pending=false;let disposed=false;
  const listener=getCurrentWindow().onCloseRequested(async event=>{
   if(pending){event.preventDefault();return;}
   const state=closeState.current;
   if(state.busy||state.editor||state.sessions.some(s=>s.transactionOpen)){
    pending=true;
    const accepted=await confirm('¿Cerrar Kubo? Se interrumpirán las operaciones activas y se descartarán las ediciones y transacciones sin confirmar. Los cambios ya confirmados no se deshacen.');
    pending=false;if(!accepted){event.preventDefault();return;}
   }
   for(const session of state.sessions)await client.disconnect(session.info.id).catch(()=>{});
  });
  void listener.then(unlisten=>{if(disposed)unlisten();}).catch(()=>setError('No se pudo activar la confirmación de cierre de ventana. Guarda o descarta tus cambios antes de cerrar Kubo.'));
  return()=>{disposed=true;void listener.then(unlisten=>unlisten()).catch(()=>{});};
 },[client,confirm]);
 const confirmDiscard=async()=>!editor||await confirm('¿Descartar la edición pendiente de este registro?');
 const updateSession=(id:string,update:Partial<WorkspaceSession>)=>setSessions(items=>items.map(s=>s.info.id===id?{...s,...update}:s));
 async function loadCatalog(id:string) {
  const tables=await client.catalog(id);updateSession(id,{tables});return tables;
 }
 async function connected(info:ConnectionInfo) {
  setSessions(items=>[...items,{info,tables:[],transactionOpen:false,sql:'SELECT current_database(), current_user;',sqlVersion:0}]);setConnection(info.id);setShowConnect(false);setTable(null);setPage(null);setEditor(null);setError('');setNotice('');setTab('Datos');++epoch.current;setBusy(true);
  try{await loadCatalog(info.id);}catch(error){setError(errorMessage(error));}finally{setBusy(false);}
 }
 async function loadTable(next:TableInfo,offset=0,options?:{sort:string|null;descending:boolean;filter:string},id=connection) {
  if(!id||operation.current)return;
  operation.current=true;const request=++epoch.current;setBusy(true);setError('');setPage(null);
  try{const data=await client.read({connectionId:id,table:next,offset,sort:options?.sort??sort,descending:options?.descending??descending,filter:options?.filter??appliedFilter});if(epoch.current===request)setPage(data);}
  catch(error){if(epoch.current===request)setError(errorMessage(error));}finally{operation.current=false;if(epoch.current===request)setBusy(false);}
 }
 async function chooseTable(next:TableInfo) {
  if(busy||!await confirmDiscard())return;setEditor(null);setDeleting(null);setNotice('');setTable(next);setSort(null);setDescending(false);setFilter('');setAppliedFilter('');setHistory([]);setTab('Datos');void loadTable(next,0,{sort:null,descending:false,filter:''});
 }
 async function selectConnection(id:string) {
  if(busy||id===connection||!await confirmDiscard())return;
  ++epoch.current;setConnection(id);setTable(null);setPage(null);setEditor(null);setDeleting(null);setError('');setNotice('');setTab('Datos');setBusy(true);
  try{await loadCatalog(id);}catch(error){setError(errorMessage(error));}finally{setBusy(false);}
 }
 async function refresh() {
  if(!connection||busy||!await confirmDiscard())return;setEditor(null);setNotice('');setError('');setBusy(true);
  try{await loadCatalog(connection);}catch(error){setError(errorMessage(error));}finally{setBusy(false);}
  if(table)await loadTable(table,page?.offset??0);
 }
 async function save(values:Record<string,string|null>) {
  if(!table||!connection||!editor||operation.current)return;
  operation.current=true;setBusy(true);setError('');setNotice('');
  try{await client.mutate({connectionId:connection,table,action:editor.mode==='update'?'update':'insert',values,identity:editor.mode==='update'?editor.row?.identity??null:null});setEditor(null);setNotice('Registro guardado.');}
  catch(error){setError(errorMessage(error));return;}
  finally{operation.current=false;setBusy(false);}
  await loadTable(table,page?.offset??0);
 }
 async function remove() {
  if(!table||!connection||!deleting||operation.current)return;operation.current=true;setBusy(true);setError('');
  try{await client.mutate({connectionId:connection,table,action:'delete',values:{},identity:deleting.identity});setDeleting(null);setNotice('Registro eliminado.');}
  catch(error){setError(errorMessage(error));return;}
  finally{operation.current=false;setBusy(false);}
  await loadTable(table,page?.offset??0);
 }
 async function openSql(statement?:string) {
  if(!await confirmDiscard())return;setEditor(null);setTab('SQL');if(statement&&current){updateSession(current.info.id,{sql:statement,sqlVersion:current.sqlVersion+1});}
 }
 async function disconnect() {
  if(!connection||!current||busy)return;
  if(!await confirm(`¿Desconectar ${current.info.name}?${current.transactionOpen?' Hay una transacción abierta en el editor; al cerrar se descartan sus cambios sin confirmar.':''}${editor?' Se descartará la edición pendiente.':''}`))return;
  try{await client.disconnect(connection);setSessions(items=>items.filter(s=>s.info.id!==connection));setConnection(null);setTable(null);setPage(null);setEditor(null);++epoch.current;setError('');}catch(error){setError(errorMessage(error));}
 }
 return <section className="db-workspace" aria-label="Administrador de bases de datos"><div className="db-workspace-actions"><Action tip="Conectar a una base PostgreSQL existente" className="db-primary" disabled={busy} onClick={async()=>{if(await confirmDiscard()){setEditor(null);setShowConnect(true);}}}><Plus size={15}/>Nueva conexión</Action></div>
 <div className="db-layout"><aside className="db-connections"><div className="db-pane-heading"><h2>Conexiones</h2><Database size={17}/></div>
 {!sessions.length&&<p className="db-empty">No hay conexiones</p>}{sessions.map(session=><div key={session.info.id} className="db-connection"><Action tip={`Abrir ${session.info.database} en ${session.info.host}:${session.info.port}`} disabled={busy} aria-pressed={connection===session.info.id} onClick={()=>void selectConnection(session.info.id)}><Database size={16}/><span>{session.info.name}<small>{session.info.host}:{session.info.port} / {session.info.database}</small></span></Action>
 {connection===session.info.id&&<div className="db-tree"><div className="db-tree-title"><ChevronDown size={14}/>{session.info.database}</div>{session.tables.filter(t=>`${t.schema}.${t.name}`.toLocaleLowerCase().includes(query.toLocaleLowerCase().trim())).map(item=><Action key={JSON.stringify([item.schema,item.name])} tip={`Abrir ${item.kind==='v'||item.kind==='m'?'vista':'tabla'} ${item.schema}.${item.name}`} aria-label={`${item.schema}.${item.name}`} aria-pressed={table?.schema===item.schema&&table.name===item.name} disabled={busy} onClick={()=>chooseTable(item)}><Table2 size={14}/><span>{item.schema}.{item.name}</span></Action>)}{!session.tables.length&&!busy&&<p className="db-empty">No hay tablas visibles</p>}</div>}</div>)}
 </aside><div className="db-main">{!current?<div className="db-welcome"><Database size={36}/><h2>Conecta una base de datos</h2><p>Añade una conexión con el usuario y los permisos que quieras utilizar.</p></div>:<>
 <div className="db-pane-heading"><div><h2>{current.info.database}{table?` / ${table.schema}.${table.name}`:''}</h2><small>PostgreSQL {current.info.version} · {current.info.user}{current.transactionOpen?' · Transacción SQL abierta':''}</small></div><div className="db-operation-bar"><Action tip="Actualizar el listado y los datos de la tabla" disabled={busy} onClick={()=>void refresh()} aria-label="Actualizar tablas"><RefreshCw size={15}/></Action><Action tip="Cerrar las conexiones de esta sesión" disabled={busy} onClick={()=>void disconnect()} aria-label="Desconectar"><Unplug size={15}/></Action></div></div>
 <div className="db-tabs" role="tablist" aria-label="Vista de base de datos">{(['Datos','Estructura','SQL'] as const).map(name=><button key={name} role="tab" aria-selected={tab===name} disabled={busy||(name!=='SQL'&&!table)} onClick={async()=>{if(name==='SQL')openSql();else if(await confirmDiscard()){setEditor(null);setTab(name);if(!page&&table)void loadTable(table);}}}>{name}</button>)}<Action tip="Preparar CREATE TABLE en el editor para revisarlo y ejecutarlo" disabled={busy} onClick={()=>openSql(`CREATE TABLE ${quoteIdentifier(table?.schema??'public')}."nueva_tabla" (\n  id bigint GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY,\n  nombre text NOT NULL\n);`)}>Nueva tabla</Action></div>
 {error&&<p role="alert" className="db-error">{error}</p>}{notice&&<p className="db-notice" role="status">{notice}</p>}{busy&&<p role="status" className="db-help">Procesando…</p>}
 <div hidden={tab!=='SQL'}><SqlEditor key={`${connection}:${current.sqlVersion}`} client={client} onBusy={setBusy} connectionId={current.info.id} database={`${current.info.name} / ${current.info.database}`} sql={current.sql} onSqlChange={value=>updateSession(current.info.id,{sql:value})} onTransaction={open=>updateSession(current.info.id,{transactionOpen:open})} onChanged={()=>{setPage(null);void loadCatalog(current.info.id).catch(error=>setError(errorMessage(error)));}} onSessionClosed={()=>{setSessions(items=>items.filter(s=>s.info.id!==current.info.id));setConnection(null);setPage(null);setTable(null);setError('La sesión se cerró. Vuelve a conectar para continuar.');}}/></div>
 {tab!=='SQL'&&(!table?<p className="db-empty">Selecciona una tabla o abre el editor SQL.</p>:page&&tab==='Datos'?<><div className="db-operation-bar"><Action tip="Crear un registro; las columnas omitidas usan sus valores predeterminados" disabled={busy||!['r','p'].includes(table.kind)} onClick={async()=>{if(await confirmDiscard())openEditor(null,'insert');}}><Plus size={14}/>Registro</Action><form className="db-filter" onSubmit={async event=>{event.preventDefault();if(!busy&&await confirmDiscard()){setEditor(null);setAppliedFilter(filter);setHistory([]);void loadTable(table,0,{sort,descending,filter});}}}><input aria-label="Filtrar valores" placeholder="Filtrar valores…" value={filter} maxLength={500} onChange={event=>setFilter(event.target.value)} disabled={busy}/><button disabled={busy}>Aplicar filtro</button></form></div>
 <div className={`db-data-area ${editor?'has-editor':''}`}><DataGrid page={page} busy={busy} onEdit={async row=>{if(await confirmDiscard())openEditor(row,'update');}} onDuplicate={async row=>{if(await confirmDiscard())openEditor(row,'duplicate');}} onDelete={async row=>{if(await confirmDiscard()){setEditor(null);setDeleting(row);}}} onSort={async column=>{if(busy||!await confirmDiscard())return;const next=sort===column?!descending:false;setSort(column);setDescending(next);setEditor(null);setHistory([]);void loadTable(table,0,{sort:column,descending:next,filter:appliedFilter});}}/>{editor&&<RecordEditor key={`${editor.id}:${table.schema}.${table.name}:${editor.mode}:${editor.row?.identity?JSON.stringify(editor.row.identity):'new'}`} columns={page.columns} row={editor.row} mode={editor.mode} busy={busy} onSave={save} onClose={async()=>{if(await confirmDiscard())setEditor(null);}}/>}</div>
 <div className="db-pagination"><span>{page.rows.length?`${page.offset+1}–${page.offset+page.rows.length}`:'0'} filas mostradas{sort?` · ${sort} ${descending?'↓':'↑'}`:''}</span><Action tip="Página anterior" disabled={busy||!history.length} onClick={async()=>{if(!await confirmDiscard())return;setEditor(null);const previous=history.at(-1)!;setHistory(items=>items.slice(0,-1));void loadTable(table,previous);}}>Anterior</Action><Action tip="Página siguiente" disabled={busy||!page.hasMore} onClick={async()=>{if(!await confirmDiscard())return;setEditor(null);setHistory(items=>[...items,page.offset]);void loadTable(table,page.offset+page.rows.length);}}>Siguiente</Action></div>{!page.editable&&<p className="db-help">La edición visual requiere una tabla con clave primaria. Puedes usar SQL para cambios explícitos.</p>}
 </>:page&&tab==='Estructura'?<><div className="db-operation-bar"><Action tip="Preparar una modificación de columnas para revisar en SQL" onClick={()=>openSql(`ALTER TABLE ${qualifiedName(table)}\n  ADD COLUMN "nueva_columna" text;`)}>Modificar estructura</Action><Action tip="Preparar DROP TABLE en SQL; ejecutar eliminará el objeto" onClick={async()=>{if(await confirm(`Se preparará una sentencia para eliminar ${table.schema}.${table.name}. Revisa el SQL antes de ejecutarlo.`,`${table.schema}.${table.name}`))void openSql(`DROP ${['v','m'].includes(table.kind)?table.kind==='m'?'MATERIALIZED VIEW':'VIEW':'TABLE'} ${qualifiedName(table)};`);}}>Eliminar objeto</Action></div><div className="db-table-scroll"><table className="db-table"><thead><tr><th>Columna</th><th>Tipo</th><th>NULL</th><th>Predeterminado</th></tr></thead><tbody>{page.columns.map(column=><tr key={column.name}><td>{column.primaryKey&&<KeyRound size={12}/>} {column.name}</td><td>{column.dataType}</td><td>{column.nullable?'Sí':'No'}</td><td>{column.generated?'Generado':column.defaultValue??'—'}</td></tr>)}</tbody></table></div></>:null)}
 </>}{error&&!current&&<p role="alert" className="db-error">{error}</p>}</div></div>
 {confirmation&&<ConfirmationDialog value={confirmation} onClose={()=>setConfirmation(null)}/>}
 {showConnect&&<ConnectionDialog client={client} onConnected={info=>void connected(info)} onClose={()=>setShowConnect(false)}/>}
 {deleting&&<Modal title="Eliminar registro" busy={busy} onClose={()=>setDeleting(null)}><p>Se eliminará un registro de {current?.info.database} / {table?.schema}.{table?.name}. Esta operación se confirma inmediatamente.</p>{error&&<p role="alert" className="db-error">{error}</p>}<div className="db-form-actions"><button disabled={busy} onClick={()=>setDeleting(null)}>Cancelar</button><button className="db-danger" disabled={busy} onClick={()=>void remove()}>Eliminar registro</button></div></Modal>}
 </section>;
}

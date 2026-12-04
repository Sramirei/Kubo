import { Tooltip } from '../../Tooltip';
import { useEffect,useState } from 'react';
import { invoke,isTauri } from '@tauri-apps/api/core';
import { errorMessage } from './client';
export type QueryEngine='postgres'|'sqlite'|'mysql'|'mongodb';
interface Favorite {id:string;title:string;engine:QueryEngine;query:string}
interface Execution {at:number;engine:QueryEngine;elapsedMs:number;succeeded:boolean;resultCount:number}
interface Library {favorites:Favorite[];historyEnabled:boolean;history:Execution[]}
interface Client {read():Promise<Library>;change(action:unknown):Promise<Library>}
export const queryLibraryClient:Client={read:()=>invoke('query_library_read'),change:action=>invoke('query_library_change',{action})};
export async function recordExecution(engine:QueryEngine,elapsedMs:number,succeeded:boolean,resultCount:number){if(!isTauri())return;await queryLibraryClient.change({kind:'record',execution:{at:Date.now(),engine,elapsedMs,succeeded,resultCount}});}
export function QueryLibrary({engine,query,onUse,blocked=false,client=queryLibraryClient}:{engine:QueryEngine;query:string;onUse(value:string):void;blocked?:boolean;client?:Client}) {
  const [library,setLibrary]=useState<Library|null>(null),[title,setTitle]=useState(''),[error,setError]=useState(''),[busy,setBusy]=useState(false);
  useEffect(()=>{let active=true;if(client===queryLibraryClient&&!isTauri())return;void client.read().then(value=>{if(active)setLibrary(value);}).catch(error=>{if(active)setError(errorMessage(error));});return()=>{active=false;};},[client]);
  async function change(action:unknown){if(busy||blocked)return;setBusy(true);setError('');try{setLibrary(await client.change(action));}catch(error){setError(errorMessage(error));}finally{setBusy(false);}}
  if(!library&&!error)return null;
  const disabled=busy||blocked;
  return <details className="db-operations"><summary>Favoritos e historial local</summary>{error&&<p role="alert" className="db-error">{error}</p>}{library&&<>
    <form onSubmit={event=>{event.preventDefault();if(title.trim()&&query.trim())void change({kind:'save',favorite:{id:crypto.randomUUID(),title,engine,query}});}}><label>Título del favorito<input value={title} disabled={disabled} maxLength={200} onChange={event=>setTitle(event.target.value)}/></label><Tooltip content={disabled ? 'Espera a que termine la operación actual.' : 'Escribe un título y una consulta de hasta 64 KiB para guardar el favorito.'}><button disabled={disabled||!title.trim()||!query.trim()||new TextEncoder().encode(query).length>65536}>Guardar consulta como favorito</button></Tooltip></form>
    <p className="db-help">Guardar copia explícitamente el texto actual al archivo local de Kubo. Revisa que no contenga contraseñas ni secretos. No guarda resultados.</p>
    {library.favorites.filter(f=>f.engine===engine).map(f=><div className="db-operation-bar" key={f.id}><strong>{f.title}</strong><button disabled={disabled} onClick={()=>onUse(f.query)}>Cargar {f.title}</button><button disabled={disabled} onClick={()=>void change({kind:'remove',id:f.id})}>Eliminar {f.title}</button></div>)}
    <label>Historial de ejecuciones<select aria-label="Historial de ejecuciones" disabled={disabled} value={library.historyEnabled?'on':'off'} onChange={event=>void change({kind:'historyEnabled',enabled:event.target.value==='on'})}><option value="off">Desactivado</option><option value="on">Guardar solo fecha, motor, duración y resultado</option></select></label>
    <p className="db-help">El historial nunca almacena SQL, documentos, resultados, credenciales ni nombres de bases. Conserva las últimas 500 ejecuciones cuando está activado.</p>
    <button disabled={disabled} onClick={()=>void client.read().then(setLibrary).catch(error=>setError(errorMessage(error)))}>Actualizar historial</button><Tooltip content={disabled ? 'Espera a que termine la operación actual.' : library.history.length ? 'Borrar los metadatos del historial guardado' : 'No hay entradas en el historial para borrar.'}><button disabled={disabled||!library.history.length} onClick={()=>void change({kind:'clearHistory'})}>Borrar historial</button></Tooltip>
    {library.history.filter(h=>h.engine===engine).slice().reverse().map((h,index)=><p key={`${h.at}:${index}`}>{new Date(h.at).toLocaleString()} · {h.elapsedMs} ms · {h.succeeded?'Completada':'Error'} · {h.resultCount} resultados</p>)}
  </>}</details>;
}

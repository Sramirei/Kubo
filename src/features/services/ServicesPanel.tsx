import {useEffect,useRef,useState} from 'react';
import {isTauri} from '@tauri-apps/api/core';
import {servicesClient} from './client';
import type {Provider,Service,ServiceAction,ServiceConfig,ServicesClient} from './types';
import {Action,Modal} from '../databases/Controls';
import './services.css';
const states={preparing:'Preparando',starting:'Iniciando',running:'Activo',stopping:'Deteniendo',stopped:'Detenido',error:'Error'};
const message=(e:unknown)=>typeof e==='string'?e:e instanceof Error?e.message:'No se pudo completar la operación.';
export function ServicesPanel({client=servicesClient,onConnect}:{client?:ServicesClient;onConnect?(config:ServiceConfig):void}){
 const available=client!==servicesClient||isTauri();
 const [items,setItems]=useState<Service[]>([]),[providers,setProviders]=useState<Provider[]>([]);
 const [error,setError]=useState(''),[busy,setBusy]=useState(false),[loading,setLoading]=useState(available),[create,setCreate]=useState(false);
 const [name,setName]=useState(''),[providerId,setProviderId]=useState(''),[port,setPort]=useState(55432),[password,setPassword]=useState('');
 const [confirm,setConfirm]=useState<{id:string|null;action:ServiceAction}|null>(null),[logs,setLogs]=useState<{name:string;text:string}|null>(null);
 const gate=useRef(false);
 async function refresh(){const rows=await client.list();if(!Array.isArray(rows)||rows.some(s=>!s?.config||!(s.state in states)))throw new Error('Kubo recibió una respuesta de servicios inválida.');setItems(rows);}
 useEffect(()=>{
  if(!available)return;
  let alive=true;let polling=false;
  async function load(){try{const [rows,options]=await Promise.all([client.list(),client.providers()]);if(!Array.isArray(rows)||!Array.isArray(options)||rows.some(s=>!s?.config||!(s.state in states)))throw new Error('Kubo recibió una respuesta de servicios inválida.');if(alive){setItems(rows);setProviders(options);setProviderId(options[0]?.id??'');}}catch(e){if(alive)setError(message(e));}finally{if(alive)setLoading(false);}}
  void load();
  const timer=window.setInterval(()=>{if(polling)return;polling=true;void client.list().then(rows=>{if(alive&&Array.isArray(rows)&&rows.every(s=>s?.config&&s.state in states))setItems(rows);}).catch(e=>{if(alive)setError(message(e));}).finally(()=>{polling=false;});},2000);
  return()=>{alive=false;window.clearInterval(timer);};
 },[client,available]);
 async function work(job:()=>Promise<void>){if(gate.current)return;gate.current=true;setBusy(true);setError('');try{await job();await refresh();}catch(e){setError(message(e));}finally{gate.current=false;setBusy(false);}}
 async function act(id:string|null,action:ServiceAction){setConfirm(null);await work(async()=>{const results=await client.action(id,action);if(!Array.isArray(results))throw new Error('Respuesta de servicios inválida.');const failures=results.filter(r=>r.error).map(r=>`${items.find(s=>s.config.id===r.id)?.config.name??r.id}: ${r.error}`);if(failures.length)setError(failures.join('\n'));});}
 const provider=providers.find(p=>p.id===providerId);
 return <section className="panel owned-services" aria-labelledby="owned-services-title">
  <div className="panel-heading"><div className="panel-title"><h2 id="owned-services-title">Instancias propias de Kubo</h2><span className="count">{items.length}</span></div><div className="group-actions">
   <Action tip="Preparar datos y configuración separados usando binarios ya instalados." disabled={!available||busy||loading||!providers.length} onClick={()=>setCreate(true)}>Preparar instancia</Action>
   <Action tip="Iniciar únicamente las instancias registradas en este panel." disabled={busy||!items.length} onClick={()=>void act(null,'start')}>Iniciar propios</Action>
   <Action tip="Detener únicamente las instancias de Kubo; PostgreSQL revierte transacciones abiertas." disabled={busy||!items.length} onClick={()=>setConfirm({id:null,action:'stop'})}>Detener propios</Action>
  </div></div>
  <p>PostgreSQL, MySQL y Apache/PHP con datos y configuración separados. Los servicios externos permanecen bajo su aplicación original.</p>
  {!available&&<p>La gestión real está disponible en la aplicación de escritorio para macOS y Linux.</p>}
  {loading&&<p role="status">Buscando proveedores para instancias propias…</p>}
  {error&&<p role="alert" className="owned-error">{error}</p>}
  {!loading&&!error&&available&&!providers.length&&<p>No hay proveedores compatibles. Se requiere PostgreSQL 14–18 o Apache con mod_php instalado. El instalador todavía no está disponible.</p>}
  {!items.length&&!loading&&!error&&<p>No has preparado instancias propias.</p>}
  <div className="owned-list">{items.map(s=><article key={s.config.id} className="owned-card"><div><h3>{s.config.name}</h3><p>{s.config.kind==='postgres'?'PostgreSQL':s.config.kind==='mysql'?'MySQL':'Apache/PHP'} · 127.0.0.1:{s.config.port}</p><p role="status">{states[s.state]}{s.healthy?' · Salud comprobada al arrancar':''}</p>{s.config.kind!=='apache'&&<p>Base: {s.config.kind==='postgres'?'postgres':'sin seleccionar'} · Usuario: {s.config.user}</p>}{s.error&&<p className="owned-error">{s.error}</p>}</div><div className="owned-actions">
   <Action tip="Iniciar esta instancia propia." aria-label={`Iniciar ${s.config.name}`} disabled={busy||s.state==='running'||s.state==='preparing'||s.state==='starting'} onClick={()=>void act(s.config.id,'start')}>Iniciar</Action>
   <Action tip="Detener con cierre supervisado; revierte transacciones abiertas." aria-label={`Detener ${s.config.name}`} disabled={busy||s.state!=='running'} onClick={()=>setConfirm({id:s.config.id,action:'stop'})}>Detener</Action>
   <Action tip="Detener y volver a arrancar conservando los datos." aria-label={`Reiniciar ${s.config.name}`} disabled={busy||s.state!=='running'} onClick={()=>setConfirm({id:s.config.id,action:'restart'})}>Reiniciar</Action>
   <Action tip="Consultar los últimos logs de esta instancia." aria-label={`Logs de ${s.config.name}`} disabled={busy} onClick={()=>void work(async()=>setLogs({name:s.config.name,text:await client.logs(s.config.id)}))}>Logs</Action>
   {s.config.kind!=='apache'&&onConnect&&<Action tip="Abrir el formulario de conexión; introduce la contraseña elegida al preparar la instancia." disabled={busy||s.state!=='running'} onClick={()=>onConnect(s.config)}>Conectar</Action>}
   {s.config.kind==='apache'&&s.state==='running'&&<Action tip="Abrir el sitio propio en tu navegador del sistema." aria-label={`Abrir sitio de ${s.config.name}`} disabled={busy} onClick={()=>void work(()=>client.open(s.config.id))}>Abrir sitio</Action>}
  </div></article>)}</div>
  <p className="panel-note">Sin autoarranque al abrir Kubo. Detener y reiniciar conservan los datos. Instala componentes compatibles desde Catálogo. MariaDB y pausa segura siguen pendientes.</p>
  {create&&<Modal title="Preparar instancia propia" busy={busy} onClose={()=>{setCreate(false);setPassword('');}}><form onSubmit={event=>{event.preventDefault();void work(async()=>{try{await client.provision({name,providerId,port,password});setCreate(false);setName('');}finally{setPassword('');}});}}>
   <p>Se creará una instancia nueva en la carpeta privada de Kubo. No usa ni modifica las bases de tu instalación existente.</p>
   <div className="db-form-grid"><label>Nombre de instancia<input required maxLength={80} disabled={busy} value={name} onChange={e=>setName(e.target.value)}/></label>
   <label>Proveedor instalado<select disabled={busy} value={providerId} onChange={e=>{setProviderId(e.target.value);setPort(providers.find(p=>p.id===e.target.value)?.kind==='apache'?8088:providers.find(p=>p.id===e.target.value)?.kind==='mysql'?53306:55432);setPassword('');}}>{providers.map(p=><option key={p.id} value={p.id}>{p.label}</option>)}</select></label>
   <label>Puerto de instancia<input required type="number" min={1024} max={65535} disabled={busy} value={port} onChange={e=>setPort(Number(e.target.value))}/></label>
   {provider?.kind!=='apache'&&<label>Contraseña inicial<input required type="password" minLength={8} maxLength={1024} autoComplete="new-password" disabled={busy} value={password} onChange={e=>setPassword(e.target.value)}/></label>}</div>
   {provider?.kind!=='apache'&&<p>Guarda esta contraseña: se usará en las conexiones TCP. Kubo no la conserva al preparar la instancia. El puerto 5432 está reservado para evitar confundirla con instalaciones existentes.</p>}
   {error&&<p role="alert">{error}</p>}<button disabled={busy||!provider||port===5432}>{busy?'Preparando…':'Crear instancia propia'}</button>
  </form></Modal>}
  {confirm&&<Modal title={confirm.action==='restart'?'Reiniciar instancia':'Detener instancias'} onClose={()=>setConfirm(null)}><p>Se {confirm.action==='restart'?'reiniciará':'detendrá'} {confirm.id?items.find(s=>s.config.id===confirm.id)?.config.name:'cada instancia propia de Kubo'}. PostgreSQL revierte las transacciones abiertas y cierra las conexiones. Los datos confirmados se conservan.</p><button onClick={()=>void act(confirm.id,confirm.action)}>{confirm.action==='restart'?'Confirmar reinicio':'Confirmar parada'}</button></Modal>}
  {logs&&<Modal title={`Logs de ${logs.name}`} onClose={()=>setLogs(null)}><pre className="owned-logs">{logs.text||'Sin logs en esta sesión.'}</pre><p>Últimos 16 KiB de esta sesión; no se conservan tras cerrar Kubo.</p></Modal>}
 </section>;
}

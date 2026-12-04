import {useEffect,useRef,useState} from 'react';
import {isTauri} from '@tauri-apps/api/core';
import {Action,Modal} from '../databases/Controls';
import {installerClient} from './client';
import type {InstallerClient,Snapshot,Role} from './types';
import './installer.css';
const names:Record<Role,string>={web:'Apache/PHP',mysql:'MySQL',postgres:'PostgreSQL'};
const phases:Record<string,string>={waiting:'Pendiente',downloading:'Adquiriendo paquete',installed:'Paquete instalado',verifying:'Verificando SHA-256',extracting:'Extrayendo',checking:'Comprobando ejecutables',preparing:'Preparando datos',starting:'Iniciando servicio',verifyingService:'Verificando conexión',complete:'Listo',error:'Error',cancelled:'Cancelado'};
const message=(e:unknown)=>typeof e==='string'?e:e instanceof Error?e.message:'No se pudo completar la instalación.';
function checked(value:Snapshot):Snapshot{
 if(!value||typeof value.needsSetup!=='boolean'||!Array.isArray(value.packages)||value.packages.some(p=>!p?.package?.id||!(p.package.role in names))||(value.job&&!Array.isArray(value.job.steps)))throw new Error('Kubo recibió una respuesta del instalador inválida.');return value;
}
const webPreview:Snapshot={needsSetup:false,destination:'',packages:[],job:null,unavailable:'La instalación real requiere la aplicación de escritorio. Esta vista web no accede al sistema.'};
export function Installer({catalog,query,client=installerClient,onDone,onView}:{catalog:boolean;query:string;client?:InstallerClient;onDone?():void;onView?():void}){
 const available=client!==installerClient||isTauri();
 const [state,setState]=useState<Snapshot|null>(available?null:webPreview),[error,setError]=useState(''),[open,setOpen]=useState(false),[selected,setSelected]=useState<string[]>([]);
 const [password,setPassword]=useState(''),[consent,setConsent]=useState(false),[ports,setPorts]=useState({web:8088,mysql:53306,postgres:55432}),[calling,setCalling]=useState(false);
 const revision=useRef(0),initialized=useRef(false),mounted=useRef(true),gate=useRef(false);
 useEffect(()=>{
  mounted.current=true;if(!available)return()=>{mounted.current=false;};
  let alive=true,polling=false;
  const load=async()=>{if(polling)return;polling=true;const epoch=revision.current;try{const value=checked(await client.snapshot());if(alive&&epoch===revision.current){setState(value);setPorts(old=>{const next={...old};for(const p of value.packages)if(p.servicePort)next[p.package.role]=p.servicePort;return next;});if(!initialized.current){initialized.current=true;setSelected(value.packages.filter(p=>p.available&&(p.package.role==='web'||p.package.role==='mysql')).map(p=>p.package.id));setOpen(value.needsSetup);}}}catch(e){if(alive&&epoch===revision.current)setError(message(e));}finally{polling=false;}};
  void load();const timer=window.setInterval(()=>void load(),1500);
  return()=>{alive=false;mounted.current=false;window.clearInterval(timer);};
 },[client,available]);
 async function call(work:()=>Promise<Snapshot>){if(gate.current)return;gate.current=true;++revision.current;setCalling(true);setError('');try{const next=checked(await work());if(mounted.current)setState(next);return next;}catch(e){if(mounted.current)setError(message(e));}finally{if(mounted.current)setCalling(false);gate.current=false;}}
 const busy=calling||state?.job?.status==='running'||state?.job?.status==='cancelling';
 const chosen=state?.packages.filter(p=>selected.includes(p.package.id))??[];
 const needPassword=chosen.some(p=>p.needsPassword);
 const invalidPort=chosen.some(p=>ports[p.package.role]<1024||ports[p.package.role]>65535||ports[p.package.role]===5432)||new Set(chosen.map(p=>ports[p.package.role])).size!==chosen.length;
 async function close(){if(busy)return;const next=await call(()=>client.dismiss());if(next){setOpen(false);onDone?.();}}
 const job=state?.job;
 const content=<>
  {error&&<p role="alert" className="installer-error">{error}</p>}
  {!state&&!error&&<p role="status">Revisando componentes y preparación inicial…</p>}
  {state?.unavailable&&<p>{state.unavailable}</p>}
  {state&&state.packages.length>0&&<form onSubmit={event=>{event.preventDefault();const input={components:selected,webPort:ports.web,mysqlPort:ports.mysql,postgresPort:ports.postgres,password,consent};void call(()=>client.start(input)).finally(()=>{setPassword('');setConsent(false);});}}>
   <p>Prepara un stack propio con configuración y datos separados. También puedes seguir usando tus instalaciones existentes desde Inicio y Bases de datos.</p>
   <div className="installer-packages">{state.packages.filter(p=>`${names[p.package.role]} ${p.package.version}`.toLocaleLowerCase().includes(query.toLocaleLowerCase().trim())).map(p=><article className="installer-package" key={p.package.id}>
    <label className="installer-pick"><input type="checkbox" title={busy?"Espera a que termine la instalación.":!p.available?"Este paquete no está disponible para este equipo.":undefined} disabled={!!busy||!p.available} checked={selected.includes(p.package.id)} onChange={event=>setSelected(ids=>event.target.checked?[...ids,p.package.id]:ids.filter(id=>id!==p.package.id))}/><strong>{names[p.package.role]}</strong><span>{p.serviceId?'Instancia preparada':p.installed?'Paquete instalado':p.package.bundled?'Incluido en Kubo':'Descarga'}</span></label>
    <dl><div><dt>Versión</dt><dd>{p.package.version}</dd></div><div><dt>Tamaño</dt><dd>{(p.package.size/1_000_000).toFixed(1)} MB{p.package.bundled?' · copia local':''}</dd></div><div><dt>Licencia</dt><dd>{p.package.license}</dd></div><div><dt>Origen</dt><dd>{p.package.source}</dd></div></dl>
    {p.error&&<p role="alert" className="installer-error">{p.error}</p>}
    <label>Puerto de {names[p.package.role]}<input type="number" title={busy?"Espera a que termine la instalación.":p.serviceId?"La instancia existente conserva su puerto; se administra desde Inicio.":!selected.includes(p.package.id)?"Selecciona este componente para configurar su puerto.":undefined} required={selected.includes(p.package.id)} min={1024} max={65535} value={p.servicePort??ports[p.package.role]} disabled={!!busy||!selected.includes(p.package.id)||!!p.serviceId} onChange={e=>setPorts(old=>({...old,[p.package.role]:Number(e.target.value)}))}/></label>
   </article>)}</div>
   <p>Selección: {chosen.map(p=>names[p.package.role]).join(', ')||'ninguna'}. Las instancias ya preparadas conservan sus datos y credenciales.</p>
   {needPassword&&!busy&&<label className="installer-password">Contraseña de las bases nuevas<input required type="password" aria-label="Contraseña de las bases nuevas" autoComplete="new-password" minLength={8} maxLength={1024} value={password} onChange={e=>setPassword(e.target.value)}/><span>Si una preparación quedó pendiente de verificar, introduce la contraseña que elegiste. El asistente no la guarda.</span></label>}
   <p className="installer-destination">Destino de componentes: <code>{state.destination}</code>. Los datos se guardan por separado y no se eliminan al cancelar.</p>
   <label className="installer-consent"><input type="checkbox" title={busy?"El consentimiento no cambia durante la instalación.":undefined} checked={consent} disabled={!!busy} onChange={e=>setConsent(e.target.checked)}/>Acepto instalar la selección en este destino, descargar desde estos proveedores con sus licencias y preparar las instancias propias.</label>
   {invalidPort&&<p role="alert" className="installer-error">Usa puertos diferentes entre 1024 y 65535; el puerto 5432 está reservado.</p>}
   <div className="installer-actions"><Action tip={!chosen.length?'Selecciona al menos un componente.':!consent?'Revisa el destino y acepta la instalación antes de continuar.':needPassword&&password.length<8?'Introduce la contraseña de las bases nuevas.':busy?'Hay una operación en curso.':'Instalar y verificar los componentes seleccionados, conservando las instalaciones existentes.'} type="submit" disabled={!!busy||!chosen.length||!consent||(needPassword&&password.length<8)||invalidPort}>Instalar y arrancar selección</Action>
   <Action tip="Quitar todos los componentes de la selección." disabled={!!busy||!selected.length} onClick={()=>setSelected([])}>Limpiar selección</Action></div>
  </form>}
  {job&&<section className="installer-job" aria-label="Progreso de instalación"><h3>{job.status==='complete'?'Selección lista':job.status==='error'?'Instalación con errores':job.status==='cancelled'?'Instalación cancelada':job.status==='cancelling'?'Cancelando instalación':'Preparando el entorno'}</h3>
   {job.steps.map(step=>{const p=state?.packages.find(p=>p.package.id===step.componentId);return <div key={step.componentId} className="installer-step"><strong>{p?names[p.package.role]:step.componentId}</strong><span role="status">{phases[step.phase]??step.phase}</span>{step.total>0&&<progress aria-label={`Progreso de ${p?names[p.package.role]:step.componentId}`} max={step.total} value={step.bytes}/>} {step.error&&<p role="alert" className="installer-error">{step.error}</p>}{step.note&&<p>{step.note}</p>}</div>;})}
   {(job.status==='running'||job.status==='cancelling')&&<><p>Al cancelar se detiene el trabajo pendiente; los componentes e instancias ya completados se conservan.</p><Action tip={job.status==='cancelling'?'Esperando el cierre seguro del trabajo actual.':'Cancelar el trabajo pendiente y limpiar únicamente su staging privado.'} disabled={calling||job.status==='cancelling'} onClick={()=>void call(()=>client.cancel(job.id))}>Cancelar instalación</Action></>}
   {job.status==='complete'&&<Action tip="Ver las instancias propias y sus controles en Inicio." onClick={()=>{setOpen(false);onDone?.();}}>Ver servicios</Action>}
  </section>}
 </>;
 if(!catalog&&!open&&!error&&!busy)return null;
 return <>{catalog&&<section className="panel installer-panel" aria-labelledby="installer-title"><div className="panel-heading"><h2 id="installer-title">Instalar componentes</h2></div>{content}</section>}
  {!catalog&&open&&<Modal title="Preparar entorno local" busy={!!busy} onClose={()=>void close()}>{content}{!busy&&<Action tip="Seguir usando Kubo y volver a este asistente desde Catálogo." onClick={()=>void close()}>Más tarde</Action>}</Modal>}
  {!catalog&&!open&&busy&&<section className="panel installer-panel"><p role="status">Hay una instalación de Kubo en curso.</p><Action tip="Abrir el progreso en Catálogo." onClick={onView}>Ver instalación</Action></section>}
  {!catalog&&!open&&error&&<p role="alert" className="installer-error">{error}</p>}
 </>;
}

import {useState} from 'react';
import type {AgentsClient,Operation} from './types';
import {Action} from '../databases/Controls';
import {errorMessage} from '../databases/client';

const STATUS:Record<string,string>={approved:'Aprobado: falta que el agente lo aplique',running:'En curso',complete:'Completado',error:'Con error',revoked:'Interrumpido por revocación',rejected:'Rechazado',expired:'Caducado'};
const STEPS:Record<string,string>={runtimeStarted:'Proyecto iniciado',runtimeReused:'Proyecto ya en marcha',runtimeStopped:'Proyecto detenido',domainCreated:'Dominio creado',domainStarted:'Dominio publicado',domainReused:'Dominio ya publicado',domainStopped:'Dominio detenido',domainRemoved:'Dominio eliminado',compensationFailed:'No se pudo revertir un paso'};

function Changes({item}:{item:Operation}){
 const {runtime,domain}=item;
 return <><ul>
  {item.action==='stop'&&<>{item.stops.map(name=><li key={name}>Detener el dominio {name}</li>)}<li>Detener el entorno del proyecto, aunque lo hayas iniciado tú</li></>}
  {runtime&&<li>{runtime.starts?'Iniciar':'Reutilizar (ya en marcha)'} el script «{runtime.script}» en el puerto {runtime.port}</li>}
  {domain&&<li>{domain.creates?'Crear y publicar':'Publicar'} el dominio {domain.name}:{domain.port} ({domain.type}) {domain.type==='proxy'?'hacia el proyecto en':'sirviendo'} <code>{domain.folder}</code></li>}
 </ul>
 {runtime&&<><p>Comando que ejecutará Kubo, un argumento por línea. Ejecuta código del proyecto con tus permisos.</p><pre className="agent-sql">{runtime.argv.join('\n')}</pre><p>Archivos revisados: {runtime.files.join(', ')}. Si cambian, este plan deja de servir.</p></>}</>;
}

function Pending({item,busy,decide}:{item:Operation;busy:boolean;decide(id:string,approve:boolean,remember:boolean):void}){
 const [remember,setRemember]=useState(false);
 const repeatable=item.action==='apply'&&!item.domain?.creates;
 return <article className="agent-plan" aria-label={`Plan de ${item.agent} para ${item.project}`}>
  <strong>{item.agent} quiere {item.action==='stop'?'detener':'preparar'} {item.project}</strong>
  <Changes item={item}/>
  {repeatable&&<label className="agent-check"><input type="checkbox" checked={remember} disabled={busy} onChange={e=>setRemember(e.target.checked)}/>No volver a preguntar a este cliente mientras la receta no cambie (solo esta sesión)</label>}
  <div className="db-operation-bar">
   <Action tip="Autorizar exactamente estos cambios; el agente debe aplicarlos antes de que caduquen (30 minutos)" disabled={busy} onClick={()=>decide(item.id,true,repeatable&&remember)}>Aprobar plan de {item.agent}</Action>
   <Action tip="Impedir que este plan se ejecute" disabled={busy} onClick={()=>decide(item.id,false,false)}>Rechazar plan de {item.agent}</Action>
  </div>
 </article>;
}

export function EnvironmentInbox({items,client,onChanged}:{items:Operation[];client:AgentsClient;onChanged():void}){
 const [busy,setBusy]=useState(false),[error,setError]=useState('');
 async function decide(id:string,approve:boolean,remember:boolean){setBusy(true);setError('');try{await client.plan(id,approve,remember);}catch(error){setError(errorMessage(error));}finally{setBusy(false);onChanged();}}
 const pending=items.filter(i=>i.status==='awaitingApproval');
 const active=items.filter(i=>i.status==='running'||i.status==='approved');
 const recent=items.filter(i=>!['awaitingApproval','running','approved'].includes(i.status)).slice(-20).reverse();
 const history=[...active,...recent];
 return <section aria-label="Planes de entorno"><h3>Planes de entorno</h3><p>Un agente con permiso de operar solo propone. Nada se inicia, publica ni detiene hasta que lo apruebes aquí.</p>
  {error&&<p className="db-error" role="alert">{error}</p>}
  {!pending.length&&<p>No hay planes pendientes de aprobación.</p>}
  {pending.map(item=><Pending key={item.id} item={item} busy={busy} decide={(...args)=>void decide(...args)}/>)}
  {!!history.length&&<details open={history.some(i=>i.status==='running'||i.status==='error')}><summary>Planes decididos y operaciones ({history.length})</summary>{history.map(item=><article key={item.id} className="agent-plan">
   <strong>{item.agent} · {item.action==='stop'?'Detener':'Preparar'} {item.project}</strong>
   <p role={item.status==='running'?'status':undefined}>{STATUS[item.status]??item.status}</p>
   {!!item.steps.length&&<p>{item.steps.map(s=>STEPS[s]??s).join(' → ')}</p>}
   {item.url&&<p>URL usada por la operación: <code>{item.url}</code></p>}
   {item.error&&<p>{item.error}</p>}
   {item.detail&&<details><summary>Detalle local (el agente no lo recibe)</summary><p>{item.detail}</p></details>}
  </article>)}</details>}
 </section>;
}

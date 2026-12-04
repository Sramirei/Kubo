import {useCallback,useEffect,useRef,useState} from 'react';
import {isTauri} from '@tauri-apps/api/core';
import {Action} from '../databases/Controls';
import {errorMessage} from '../databases/client';
import {agentsClient} from './client';
import {snapshotValue,type AgentsClient,type Available,type Proposal,type Snapshot} from './types';
import {ProposalInbox} from './ProposalInbox';
import './agents.css';
export function AgentSettings({client=agentsClient,onOpened}:{client?:AgentsClient;onOpened?(proposal:Proposal):void}){
 const native=client!==agentsClient||isTauri();
 const [state,setState]=useState<Snapshot|null>(null),[available,setAvailable]=useState<Available[]>([]),[name,setName]=useState(''),[environment,setEnvironment]=useState(false),[proposals,setProposals]=useState(true),[selection,setSelection]=useState<string[]>([]),[configuration,setConfiguration]=useState<{json:string;toml:string}|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState('');
 const revision=useRef({value:0,mounted:true}),working=useRef(false);
 const load=useCallback(async()=>{if(!native||working.current)return;const current=++revision.current.value;try{const result=snapshotValue(await client.snapshot());if(current===revision.current.value&&revision.current.mounted)setState(result);}catch(error){if(current===revision.current.value&&revision.current.mounted)setError(errorMessage(error));}},[client,native]);
 useEffect(()=>{const lifecycle=revision.current;lifecycle.mounted=true;queueMicrotask(()=>void load());const interval=setInterval(()=>void load(),3000);return()=>{clearInterval(interval);lifecycle.mounted=false;lifecycle.value++;};},[load]);
 async function resources(){const items=await client.available();if(!Array.isArray(items)||items.some(a=>!a||typeof a.label!=='string'||!a.selection))throw new Error('La respuesta de recursos no es válida.');setAvailable(items);setSelection([]);}
 async function action(run:()=>Promise<void>){if(working.current)return;working.current=true;revision.current.value++;setBusy(true);setError('');try{await run();}catch(error){setError(errorMessage(error));}finally{working.current=false;setBusy(false);}}
 return <section className="panel agent-settings" aria-label="Agentes de IA"><h2>Agentes de IA</h2><p>Conecta un agente externo compatible con MCP. Solo recibirá los recursos que autorices durante esta sesión de Kubo. El proveedor del agente puede procesar ese contexto fuera de tu equipo.</p>
 {!native?<p>MCP está disponible en la aplicación de escritorio de macOS y Linux.</p>:<>
 {error&&<p className="db-error" role="alert">{error}</p>}{busy&&<p role="status">Actualizando agentes…</p>}
 <div className="db-operation-bar"><Action tip="Consultar clientes, permisos y propuestas actuales" disabled={busy} onClick={()=>void load()}>Actualizar agentes</Action>{state&&<Action tip={state.enabled?'Revocar todos los clientes y cerrar el puente local':'Abrir el puente local; no instala ni configura agentes'} disabled={busy} onClick={()=>void action(async()=>{const result=snapshotValue(await client.enable(!state.enabled));setState(result);setConfiguration(null);if(result.enabled)await resources();else{setAvailable([]);setSelection([]);}})}>{state.enabled?'Desactivar MCP':'Activar MCP'}</Action>}</div>
 {state?.enabled&&<><form onSubmit={event=>{event.preventDefault();void action(async()=>{const input={name,environment,proposals,selections:available.filter(a=>selection.includes(JSON.stringify(a.selection))).map(a=>a.selection)};setState(snapshotValue(await client.create(input)));setName('');setSelection([]);setConfiguration(null);});}}>
 <fieldset disabled={busy}><legend>Autorizar un cliente</legend><label>Nombre del cliente<input aria-label="Nombre del cliente" maxLength={120} value={name} onChange={e=>setName(e.target.value)} placeholder="Claude Code, Codex…"/></label>
 <label className="agent-check"><input type="checkbox" checked={environment} onChange={e=>setEnvironment(e.target.checked)}/>Compartir diagnóstico del entorno sin rutas ni logs</label>
 <label className="agent-check"><input type="checkbox" checked={proposals} onChange={e=>setProposals(e.target.checked)}/>Permitir propuestas SQL para revisión</label>
 <Action tip="Listar conexiones PostgreSQL abiertas y dominios para elegir qué compartir" disabled={busy} onClick={()=>void action(resources)}>Elegir recursos disponibles</Action>
 <div className="agent-resources">{available.map((a,index)=>{const key=JSON.stringify(a.selection);return <label className="agent-check" key={key}><input aria-label={a.label} type="checkbox" checked={selection.includes(key)} onChange={e=>setSelection(old=>e.target.checked?[...old,key]:old.filter(k=>k!==key))}/><span>{a.label}</span><span className="sr-only"> recurso {index+1}</span></label>;})}</div>
 {!available.length&&<p>Abre una conexión PostgreSQL o crea un dominio para compartirlo. El diagnóstico se puede autorizar por separado.</p>}

 </fieldset>
 <button type="submit" disabled={busy||!name.trim()||(!environment&&!selection.length)} title="Escribe un nombre y selecciona diagnóstico o al menos un recurso">Autorizar cliente</button></form>
 <p>Los clientes conservan sus cuentas y límites de uso. Kubo no configura ni cobra acceso a modelos. Al reiniciar Kubo tendrás que volver a autorizar recursos.</p>
 <section aria-label="Clientes autorizados"><h3>Clientes autorizados</h3>{!state.clients.length&&<p>No hay clientes autorizados.</p>}{state.clients.map(c=><article key={c.id} className="agent-client"><strong>{c.name}</strong><p>{c.environment?'Diagnóstico autorizado. ':''}{c.resources.length} recursos · {c.proposals?'Permite propuestas':'Sin propuestas'} · {c.lastSeen?`Última actividad: ${new Date(c.lastSeen).toLocaleTimeString()}`:'Todavía sin actividad'}</p><ul>{c.resources.map(r=><li key={r.id}>{r.label}</li>)}</ul><div className="db-operation-bar"><Action tip="Mostrar bloques sin secretos para pegar en la configuración del agente; no modifica otros programas" disabled={busy} onClick={()=>void action(async()=>{const value=await client.configuration(c.id);if(!value||typeof value.json!=='string'||typeof value.toml!=='string')throw new Error('La respuesta de configuración no es válida.');setConfiguration(value);})}>Ver configuración de {c.name}</Action><Action tip="Retirar inmediatamente sus permisos y propuestas pendientes" disabled={busy} onClick={()=>void action(async()=>{setState(snapshotValue(await client.revoke(c.id)));setConfiguration(null);})}>Revocar {c.name}</Action></div></article>)}</section>
 {configuration&&<section aria-label="Conectar el agente"><h3>Configuración del cliente</h3><p>Copia el bloque correspondiente en tu cliente MCP. Mantén Kubo abierto. La ruta y los argumentos están separados; no se necesita ejecutar un comando de shell.</p><label>Claude Code y clientes JSON<textarea aria-label="Configuración JSON" readOnly rows={7} value={configuration.json}/></label><label>Codex (TOML)<textarea aria-label="Configuración TOML" readOnly rows={5} value={configuration.toml}/></label></section>}
 <ProposalInbox items={state.proposals} client={client} onOpened={onOpened} onChanged={()=>void load()}/>
 <details><summary>Actividad local</summary>{!state.activity.length&&<p>Sin actividad.</p>}{state.activity.slice(-20).reverse().map((a,i)=><p key={`${a.at}-${i}`}>{new Date(a.at).toLocaleTimeString()} · {a.tool} · {a.succeeded?'Correcto':'Rechazado'}</p>)}</details>
 </>}
 </>}
 </section>;
}

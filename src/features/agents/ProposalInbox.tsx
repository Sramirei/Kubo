import {useState} from 'react';
import type {AgentsClient,Proposal} from './types';
import {Action} from '../databases/Controls';
import {errorMessage} from '../databases/client';
export const PROPOSAL_EVENT='kubo-agent-proposal';
export function openAgentProposal(proposal:Proposal){window.dispatchEvent(new CustomEvent<Proposal>(PROPOSAL_EVENT,{detail:proposal}));}
export function ProposalInbox({items,client,onOpened,onChanged}:{items:Proposal[];client:AgentsClient;onOpened?(proposal:Proposal):void;onChanged():void}){
 const [busy,setBusy]=useState(false),[error,setError]=useState('');
 async function action(id:string,open:boolean){setBusy(true);setError('');try{const p=await client.proposal(id,open);if(open)onOpened?.(p);onChanged();}catch(error){setError(errorMessage(error));}finally{setBusy(false);}}
 return <section aria-label="Propuestas de agentes"><h3>Propuestas SQL</h3><p>El agente prepara SQL; ejecutarlo requiere una acción tuya en el editor. Revisa el destino y el contenido.</p>{error&&<p role="alert">{error}</p>}{!items.some(p=>p.status==='pending')&&<p>No hay propuestas pendientes.</p>}{items.filter(p=>p.status==='pending').map(p=><details key={p.id}><summary>{p.title} · {p.agent}</summary><p>Destino: {p.destination}</p><pre className="agent-sql">{p.sql}</pre><div className="db-operation-bar"><Action tip="Abrir un borrador separado; conserva el SQL que ya tengas escrito y no ejecuta la propuesta" disabled={busy} onClick={()=>void action(p.id,true)}>Abrir {p.title} en editor</Action><Action tip="Descartar esta propuesta sin ejecutar SQL" disabled={busy} onClick={()=>void action(p.id,false)}>Descartar {p.title}</Action></div></details>)}</section>;
}

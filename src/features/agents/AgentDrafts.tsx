import {useEffect,useState} from 'react';
import {SqlEditor} from '../databases/SqlEditor';
import {Action} from '../databases/Controls';
import {useDatabaseCloseGuard} from '../databases/CloseCoordinator';
import type {DatabaseClient} from '../databases/types';
import type {Proposal} from './types';
import {PROPOSAL_EVENT} from './ProposalInbox';
interface Props {client:DatabaseClient;blocked:boolean;onBusy(busy:boolean):void;onTransaction(id:string,open:boolean):void;onChanged(id:string):void;confirm(message:string):Promise<boolean>}
function Draft({proposal,onClose,...props}:Props&{proposal:Proposal;onClose():void}){
 const [sql,setSql]=useState(proposal.sql),[busy,setBusy]=useState(false),[transaction,setTransaction]=useState(false),[closed,setClosed]=useState(false);
 useDatabaseCloseGuard({label:`Propuesta ${proposal.title}`,busy,dirty:!!sql,transactionOpen:transaction},async()=>onClose());
 return <section className="agent-drafts" aria-label={`Borrador de agente ${proposal.title}`}><div className="db-operation-bar"><h3>{proposal.title} · {proposal.agent}</h3><Action tip={transaction?'Confirma o revierte la transacción antes de cerrar este borrador':'Descartar este borrador separado; conserva los borradores del editor principal'} disabled={busy||props.blocked||transaction} onClick={()=>{void (async()=>{if(!sql.trim()||await props.confirm('¿Descartar este borrador de agente? El SQL del editor principal se conserva.'))onClose();})();}}>Cerrar propuesta {proposal.title}</Action></div><p className="db-help">Propuesta externa. Revisa el SQL y el destino antes de ejecutarlo. Comparte la sesión SQL y sus transacciones con el editor de esta conexión.</p>{closed&&<p role="alert">La conexión está cerrada. Este borrador no reconecta ni ejecuta automáticamente.</p>}<SqlEditor client={props.client} connectionId={proposal.connectionId} database={`${proposal.destination} · ${proposal.agent}`} sql={sql} onSqlChange={setSql} blocked={props.blocked||closed} onBusy={value=>{setBusy(value);props.onBusy(value);}} onTransaction={value=>{setTransaction(value);props.onTransaction(proposal.connectionId,value);}} onChanged={()=>props.onChanged(proposal.connectionId)} onSessionClosed={()=>{setClosed(true);setTransaction(false);}}/></section>;
}
export function AgentDrafts(props:Props){
 const [items,setItems]=useState<Proposal[]>([]);
 useEffect(()=>{function receive(event:Event){const p=(event as CustomEvent<Proposal>).detail;if(!p||typeof p.id!=='string'||typeof p.sql!=='string'||typeof p.connectionId!=='string')return;setItems(old=>old.some(i=>i.id===p.id)?old:[...old,p]);}window.addEventListener(PROPOSAL_EVENT,receive);return()=>window.removeEventListener(PROPOSAL_EVENT,receive);},[]);
 return <>{items.map(p=><Draft key={p.id} {...props} proposal={p} onClose={()=>{setItems(old=>old.filter(i=>i.id!==p.id));}}/>)}</>;
}

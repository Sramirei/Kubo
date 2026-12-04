import {SERVICE_CONNECTION_EVENT} from '../services/types';
import { lazy, Suspense, useEffect, useState } from 'react';
import { DatabaseCloseCoordinator } from './CloseCoordinator';
import {PROPOSAL_EVENT} from '../agents/ProposalInbox';
import { DatabaseWorkspace } from './DatabaseWorkspace';
import type { DatabaseEngine } from './engineTypes';
const SqliteWorkspace=lazy(()=>import('./sqlite/SqliteWorkspace').then(module=>({default:module.SqliteWorkspace})));
const MysqlWorkspace=lazy(()=>import('./mysql/MysqlWorkspace').then(module=>({default:module.MysqlWorkspace})));
const MongoWorkspace=lazy(()=>import('./mongo/MongoWorkspace').then(module=>({default:module.MongoWorkspace})));
const choices:{id:DatabaseEngine;label:string}[]=[{id:'postgres',label:'PostgreSQL'},{id:'sqlite',label:'SQLite'},{id:'mysql',label:'MySQL / MariaDB'},{id:'mongodb',label:'MongoDB'}];
export function DatabaseHub({query}:{query:string}){
  const [selected,setSelected]=useState<DatabaseEngine>('postgres');
  useEffect(()=>{const showPostgres=()=>setSelected('postgres');window.addEventListener(PROPOSAL_EVENT,showPostgres);return()=>window.removeEventListener(PROPOSAL_EVENT,showPostgres);},[]);
  const [visited,setVisited]=useState<Set<DatabaseEngine>>(()=>new Set(['postgres']));
  function choose(engine:DatabaseEngine){setVisited(previous=>new Set([...previous,engine]));setSelected(engine);}
  useEffect(()=>{const open=(event:Event)=>{const config=(event as CustomEvent<{kind:string}>).detail;choose(config?.kind==='mysql'?'mysql':'postgres');};window.addEventListener(SERVICE_CONNECTION_EVENT,open);return()=>window.removeEventListener(SERVICE_CONNECTION_EVENT,open);},[]);
  return <DatabaseCloseCoordinator><section className="db-hub" aria-label="Motores de bases de datos">
    <div className="db-engine-picker"><label>Motor<select aria-label="Motor de base de datos" value={selected} onChange={event=>choose(event.target.value as DatabaseEngine)}>{choices.map(choice=><option key={choice.id} value={choice.id}>{choice.label}</option>)}</select></label></div>
    <div hidden={selected!=='postgres'}><DatabaseWorkspace query={selected==='postgres'?query:''} onEngineChange={choose}/></div>
    <Suspense fallback={<p role="status">Cargando administrador…</p>}>
      {visited.has('sqlite')&&<div hidden={selected!=='sqlite'}><SqliteWorkspace query={selected==='sqlite'?query:''}/></div>}
      {visited.has('mysql')&&<div hidden={selected!=='mysql'}><MysqlWorkspace query={selected==='mysql'?query:''}/></div>}
      {visited.has('mongodb')&&<div hidden={selected!=='mongodb'}><MongoWorkspace query={selected==='mongodb'?query:''}/></div>}
    </Suspense>
  </section></DatabaseCloseCoordinator>;
}

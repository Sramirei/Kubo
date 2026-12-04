import { useRef, useState } from 'react';
import { Play, Square } from 'lucide-react';
import type { DatabaseClient, QueryOutcome } from './types';
import { Action } from './Controls';
import { errorMessage } from './client';
import { QueryLibrary, recordExecution } from './QueryLibrary';
import { SqlHighlight } from './SqlHighlight';
let nextOperation=0;
export function SqlEditor({ client, connectionId, database, sql, onSqlChange, blocked = false, onBusy, onTransaction, onSessionClosed, onChanged, confirmReplace }: {client:DatabaseClient;connectionId:string;database:string;sql:string;blocked?:boolean;onSqlChange(value:string):void;onBusy(busy:boolean):void;onTransaction(open:boolean):void;onSessionClosed():void;onChanged():void;confirmReplace?(statement:string):Promise<boolean>}) {
 const [seconds,setSeconds]=useState(30);const [busy,setBusy]=useState(false);const [result,setResult]=useState<QueryOutcome|null>(null);const [error,setError]=useState('');const [activeResult,setActiveResult]=useState(0);
 const editor=useRef<HTMLTextAreaElement>(null);const activeOperation=useRef<string|null>(null);const highlight=useRef<HTMLPreElement>(null);
 async function run(statement?:string) {
  if(busy||blocked)return;setBusy(true);onBusy(true);setError('');setResult(null);setActiveResult(0);
  const operationId=`${Date.now()}-${++nextOperation}`;activeOperation.current=operationId;
  const selected=editor.current?.value.slice(editor.current.selectionStart,editor.current.selectionEnd);
  try {const outcome=await client.execute({connectionId,operationId,sql:statement??(selected?.trim()?selected:sql),timeoutSeconds:seconds});setResult(outcome);void recordExecution('postgres',outcome.elapsedMs,!outcome.error,outcome.results.length).catch(error=>setError(`Consulta ejecutada; no se pudo registrar el historial. ${errorMessage(error)}`));onTransaction(outcome.transactionOpen);if(outcome.sessionClosed)onSessionClosed();else onChanged();}
  catch(error){setError(errorMessage(error));}finally{activeOperation.current=null;setBusy(false);onBusy(false);}
 }
 const current=result?.results[activeResult];
 return <section className="db-sql" aria-label="Editor SQL"><div className="db-operation-bar"><Action tip="Ejecutar la selección o todo el contenido en la base indicada" disabled={busy||blocked||!sql.trim()} onClick={()=>void run()}><Play size={14}/>Ejecutar</Action><Action tip="Solicitar la cancelación a PostgreSQL" disabled={!busy} onClick={()=>{void client.cancel(connectionId,activeOperation.current??'').catch(error=>setError(errorMessage(error)));}}><Square size={13}/>Cancelar consulta</Action><label>Tiempo máximo<input aria-label="Tiempo máximo de consulta" type="number" min={1} max={600} value={seconds} disabled={busy||blocked} onChange={event=>setSeconds(Number(event.target.value))}/>s</label><Action tip="Confirmar la transacción abierta en este editor" disabled={busy||blocked} onClick={()=>void run('COMMIT')}>COMMIT</Action><Action tip="Deshacer la transacción abierta en este editor" disabled={busy||blocked} onClick={()=>void run('ROLLBACK')}>ROLLBACK</Action></div>
 <label className="db-sql-input">Consulta SQL<div className="db-code"><pre ref={highlight} aria-hidden="true"><SqlHighlight sql={sql}/></pre><textarea aria-label="Consulta SQL" ref={editor} spellCheck={false} maxLength={262144} value={sql} disabled={busy||blocked} onScroll={event=>{if(highlight.current){highlight.current.scrollTop=event.currentTarget.scrollTop;highlight.current.scrollLeft=event.currentTarget.scrollLeft;}}} onChange={event=>onSqlChange(event.target.value)} onKeyDown={event=>{if((event.metaKey||event.ctrlKey)&&event.key==='Enter'){event.preventDefault();void run();}}}/></div></label>
 <QueryLibrary engine="postgres" query={sql} blocked={busy||blocked} onUse={value=>{void (async()=>{if(!sql.trim()||await confirmReplace?.(value))onSqlChange(value);})();}}/>
 <p className="db-help">Destino: {database} · Las consultas pueden modificar datos y estructura. ⌘/Ctrl+Enter ejecuta la selección o el contenido.</p>
 {busy&&<p role="status">Ejecutando consulta…</p>}{error&&<p role="alert" className="db-error">{error}</p>}
 {result&&<><div className="db-result-heading"><span>{result.elapsedMs} ms</span>{result.transactionOpen&&<strong>Transacción abierta</strong>}{current&&<span>{current.affectedRows===null?'Conteo de filas no confirmado':`${current.affectedRows} filas informadas por PostgreSQL`}</span>}</div>{result.error&&<p className="db-error" role="alert">{result.error}</p>}{result.warning&&<p className="db-help">{result.warning}</p>}<div className="db-result-tabs">{result.results.map((_,i)=><button key={i} onClick={()=>setActiveResult(i)} aria-pressed={i===activeResult}>Resultado {i+1}</button>)}</div>
 {current&&current.columns.length>0?<div className="db-table-scroll" tabIndex={0} aria-label="Resultado SQL"><table className="db-table"><thead><tr>{current.columns.map((name,i)=><th key={i}>{name}</th>)}</tr></thead><tbody>{current.rows.map((row,r)=><tr key={r}>{row.map((value,c)=><td key={c} className={value===null?'db-null':''}>{value===null?'NULL':value}</td>)}</tr>)}</tbody></table>{!current.rows.length&&<p className="db-empty">Sin filas.</p>}</div>:current&&<p className="db-empty">Sentencia completada.</p>}</>}
 </section>;
}

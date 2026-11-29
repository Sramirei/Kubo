import { useState } from 'react';
import { Modal } from './Controls';
import type { ConnectionInfo, DatabaseClient } from './types';
import { errorMessage } from './client';
export function ConnectionDialog({ client, onConnected, onClose }: { client: DatabaseClient; onConnected(info: ConnectionInfo): void; onClose(): void }) {
 const [input,setInput]=useState({name:'PostgreSQL local',host:'127.0.0.1',port:5432,database:'postgres',user:'',password:''});
 const [busy,setBusy]=useState(false);const [error,setError]=useState('');
 return <Modal title="Nueva conexión" onClose={onClose} busy={busy}><form onSubmit={async event=>{
  event.preventDefault();setBusy(true);setError('');
  try { const info=await client.connect(input);onConnected(info); }
  catch(error){setError(errorMessage(error));}
  finally{setInput(previous=>({...previous,password:''}));setBusy(false);}
 }}>
  <div className="db-form-grid"><label>Motor<select disabled value="postgres"><option value="postgres">PostgreSQL</option></select></label>
  {(['name','host','port','database','user','password'] as const).map(key=><label key={key}>
   {{name:'Nombre de conexión',host:'Host',port:'Puerto',database:'Base de datos',user:'Usuario',password:'Contraseña'}[key]}
   <input name={key} required={key!=='password'} type={key==='password'?'password':key==='port'?'number':'text'} autoComplete={key==='password'?'new-password':'off'} spellCheck={false} min={key==='port'?1:undefined} max={key==='port'?65535:undefined} maxLength={key==='password'?4096:256} value={input[key]} disabled={busy} onChange={event=>setInput({...input,[key]:key==='port'?Number(event.target.value):event.target.value})} />
  </label>)}</div><p className="db-help">La conexión dura esta sesión. La contraseña no se guarda. Usa localhost, 127.0.0.1 o ::1.</p>
  {error&&<p role="alert" className="db-error">{error}</p>}
  <div className="db-form-actions"><button type="button" disabled={busy} onClick={onClose}>Cancelar</button><button className="db-primary" disabled={busy}>{busy?'Conectando…':'Conectar'}</button></div>
 </form></Modal>;
}

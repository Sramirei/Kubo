import { useState } from 'react';
import type { DatabaseEngine } from './engineTypes';
import { Modal } from './Controls';
import type { ConnectionInfo, ConnectionProfile, DatabaseClient } from './types';
import { errorMessage } from './client';
export function ConnectionDialog({ client, onConnected, onClose, profile, onEngineChange }: { onEngineChange?(engine:DatabaseEngine):void; profile?: ConnectionProfile; client: DatabaseClient; onConnected(info: ConnectionInfo, remember?: boolean): void; onClose(): void }) {
 const [input,setInput]=useState({name:profile?.name??'PostgreSQL local',host:profile?.host??'127.0.0.1',port:profile?.port??5432,database:profile?.database??'postgres',user:profile?.user??'',password:''});
 const [remember,setRemember]=useState(true);
 const [busy,setBusy]=useState(false);const [error,setError]=useState('');
 return <Modal title="Nueva conexión" onClose={onClose} busy={busy}><form onSubmit={async event=>{
  event.preventDefault();setBusy(true);setError('');
  try { const info=await client.connect(input);onConnected(info,remember); }
  catch(error){setError(errorMessage(error));}
  finally{setInput(previous=>({...previous,password:''}));setBusy(false);}
 }}>
  <div className="db-form-grid"><label>Motor<select aria-label="Motor" disabled={busy} defaultValue="postgres" onChange={event=>{if(event.target.value!=='postgres'&&onEngineChange){onClose();onEngineChange(event.target.value as DatabaseEngine);}}}><option value="postgres">PostgreSQL</option><option value="mysql" disabled={!onEngineChange}>MySQL / MariaDB</option><option value="sqlite" disabled={!onEngineChange}>SQLite</option><option value="mongodb" disabled={!onEngineChange}>MongoDB</option></select></label>
  {(['name','host','port','database','user','password'] as const).map(key=><label key={key}>
   {{name:'Nombre de conexión',host:'Host',port:'Puerto',database:'Base de datos',user:'Usuario',password:'Contraseña'}[key]}
   <input name={key} required={key!=='password'} type={key==='password'?'password':key==='port'?'number':'text'} autoComplete={key==='password'?'new-password':'off'} spellCheck={false} min={key==='port'?1:undefined} max={key==='port'?65535:undefined} maxLength={key==='password'?4096:256} value={input[key]} disabled={busy} onChange={event=>setInput({...input,[key]:key==='port'?Number(event.target.value):event.target.value})} />
  </label>)}<label>Guardar conexión<select value={remember?'yes':'no'} disabled={busy} onChange={event=>setRemember(event.target.value==='yes')}><option value="yes">Guardar contraseña y conectar al iniciar</option><option value="no">Solo esta sesión</option></select></label></div><p className="db-help">Host local: localhost, 127.0.0.1 o ::1. «local host» se interpreta como localhost. Los hosts remotos no están disponibles todavía. La contraseña se guarda en el almacén seguro del sistema para conectar automáticamente. Kubo no vuelve a mostrarla.</p>
  {error&&<p role="alert" className="db-error">{error}</p>}
  <div className="db-form-actions"><button type="button" disabled={busy} onClick={onClose}>Cancelar</button><button className="db-primary" disabled={busy}>{busy?'Conectando…':'Conectar'}</button></div>
 </form></Modal>;
}

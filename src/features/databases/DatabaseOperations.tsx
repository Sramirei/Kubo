import { useState } from 'react';
import type { DatabaseOperationInput } from './types';
import { Action } from './Controls';
export function DatabaseOperations({database,busy,onOperation}:{database:string;busy:boolean;onOperation(operation:DatabaseOperationInput['operation'],newName?:string):Promise<void>}) {
 const [name,setName]=useState(database);
 const protectedDatabase=['postgres','template0','template1'].includes(database);
 return <section className="db-operations" aria-label="Operaciones de base de datos"><h2>Operaciones de {database}</h2>
 <p>Estas acciones afectan a toda la base, incluidos sus esquemas y tablas. Se cerrarán las sesiones de Kubo de esta base; las transacciones sin confirmar se revertirán. Otras aplicaciones deben desconectarse por su cuenta.</p>
 {protectedDatabase&&<p className="db-help">Kubo protege las bases del sistema postgres, template0 y template1.</p>}
 <form onSubmit={event=>{event.preventDefault();void onOperation('rename',name);}}><label>Nuevo nombre de la base<input value={name} required maxLength={63} disabled={busy||protectedDatabase} onChange={event=>setName(event.target.value)}/></label><button disabled={busy||protectedDatabase||!name.trim()||name===database}>Renombrar base de datos…</button></form>
 <div><h3>Eliminar base de datos</h3><p>Se eliminarán todos sus datos. Esta acción no se puede deshacer y no fuerza el cierre de conexiones externas.</p><Action tip="Eliminar toda la base después de escribir su nombre para confirmar" className="db-danger" disabled={busy||protectedDatabase} onClick={()=>void onOperation('drop')}>Eliminar base de datos…</Action></div>
 </section>;
}

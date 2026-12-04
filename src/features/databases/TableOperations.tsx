import { Tooltip } from '../../Tooltip';
import { useState } from 'react';
import type { TableInfo, TableOperationInput } from './types';
import { Action } from './Controls';
export function TableOperations({ table, busy, onOperation }: { table: TableInfo; busy: boolean; onOperation(operation: TableOperationInput['operation'], newName?: string): Promise<void> }) {
  const [name, setName] = useState(table.name);
  const ordinary = ['r', 'p'].includes(table.kind);
  return <section className="db-operations" aria-label="Operaciones de tabla"><h2>Operaciones de {table.schema}.{table.name}</h2><p className="db-help">Se aplican a este objeto y se confirman aparte del editor SQL. PostgreSQL comprobará tus permisos y las dependencias.</p>
    <form onSubmit={event => { event.preventDefault(); void onOperation('rename', name); }}><h3>Renombrar</h3><label>Nuevo nombre<input value={name} required disabled={busy} onChange={event => setName(event.target.value)} /></label><Tooltip content={busy ? 'Espera a que termine la operación actual.' : 'Escribe un nombre diferente del actual para renombrar el objeto.'}><button disabled={busy || name === table.name}>Renombrar {ordinary ? 'tabla' : 'vista'}</button></Tooltip></form>
    <div><h3>Vaciar tabla</h3><p>Elimina todos los registros y conserva columnas, índices y secuencias. Si tiene particiones o tablas heredadas, sus registros también se incluyen. No elimina registros de otras tablas mediante CASCADE.</p><Action tip={ordinary ? 'Vaciar todos los registros después de confirmar el nombre completo' : 'Solo las tablas admiten TRUNCATE'} className="db-danger" disabled={busy || !ordinary} onClick={() => void onOperation('truncate')}>Vaciar tabla…</Action></div>
    <div><h3>Eliminar {ordinary ? 'tabla' : 'vista'}</h3><p>Elimina el objeto y sus datos. Si otros objetos dependen de él, PostgreSQL rechazará la operación; no se usa CASCADE.</p><Action tip="Eliminar únicamente este objeto, después de confirmar su nombre completo" className="db-danger" disabled={busy} onClick={() => void onOperation('drop')}>Eliminar {ordinary ? 'tabla' : 'vista'}…</Action></div>
  </section>;
}

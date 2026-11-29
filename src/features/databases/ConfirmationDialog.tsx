import { useState } from 'react';
import { Modal } from './Controls';
export interface Confirmation { message: string; required?: string; resolve(value: boolean): void }
export function ConfirmationDialog({ value, onClose }: {value: Confirmation; onClose(): void}) {
 const [input,setInput]=useState('');
 function finish(accepted:boolean) { value.resolve(accepted);onClose(); }
 return <Modal title="Confirmar operación" onClose={()=>finish(false)}><p>{value.message}</p><form onSubmit={event=>{event.preventDefault();if(!value.required||input===value.required)finish(true);}}>{value.required&&<label className="db-confirm-input">Escribe {value.required}<input value={input} onChange={event=>setInput(event.target.value)} autoComplete="off"/></label>}<div className="db-form-actions"><button type="button" onClick={()=>finish(false)}>Cancelar</button><button className="db-primary" disabled={!!value.required&&input!==value.required}>Continuar</button></div></form></Modal>;
}

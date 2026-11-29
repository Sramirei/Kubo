import { useEffect, useId, useRef } from 'react';
import type { ButtonHTMLAttributes, ReactNode } from 'react';
import { Tooltip } from '../../Tooltip';
export function Action({ tip, children, ...props }: ButtonHTMLAttributes<HTMLButtonElement> & { tip: string }) {
 return <Tooltip content={tip}><button type="button" {...props}>{children}</button></Tooltip>;
}
export function Modal({ title, children, onClose, busy = false }: { title: string; children: ReactNode; onClose(): void; busy?: boolean }) {
 const ref = useRef<HTMLDialogElement>(null); const id=useId();
 useEffect(()=>{const dialog=ref.current;dialog?.showModal();return()=>dialog?.close();},[]);
 return <dialog className="db-dialog" ref={ref} aria-labelledby={id} onCancel={event=>{event.preventDefault();if(!busy)onClose();}}>
  <div className="db-dialog-heading"><h2 id={id}>{title}</h2><Action tip="Cerrar sin guardar" aria-label="Cerrar" disabled={busy} onClick={onClose}>×</Action></div>{children}
 </dialog>;
}

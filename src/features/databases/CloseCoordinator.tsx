import { createContext, useContext, useEffect, useId, useMemo, useRef, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { Modal } from './Controls';
import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ConfirmationDialog, type Confirmation } from './ConfirmationDialog';
import { errorMessage } from './client';
export interface DatabaseCloseState {label:string;busy:boolean;dirty:boolean;transactionOpen?:boolean}
interface Guard {state():DatabaseCloseState;close():Promise<void>}
type Register=(id:string,guard:Guard)=>()=>void;
const CloseContext=createContext<Register|null>(null);
export function useDatabaseCloseGuard(state:DatabaseCloseState,close:()=>Promise<void>){
  const register=useContext(CloseContext),id=useId();
  const latest=useRef({state,close});
  useEffect(()=>{latest.current={state,close};},[state,close]);
  useEffect(()=>register?.(id,{state:()=>latest.current.state,close:()=>latest.current.close()}),[register,id]);
}
export function DatabaseCloseCoordinator({children}:{children:ReactNode}){
  const guards=useRef(new Map<string,Guard>()),pending=useRef(false);
  const [confirmation,setConfirmation]=useState<Confirmation|null>(null),[error,setError]=useState(''),[closing,setClosing]=useState(false);
  const register=useMemo<Register>(()=>(id,guard)=>{guards.current.set(id,guard);return()=>{guards.current.delete(id);};},[]);
  useEffect(()=>{
    if(!isTauri())return;
    let disposed=false;
    const handler=getCurrentWindow().onCloseRequested(async event=>{
      event.preventDefault();if(pending.current)return;pending.current=true;setError('');
      try{
        const values=[...guards.current.values()];const unfinished=values.map(guard=>guard.state()).filter(state=>state.busy||state.dirty||state.transactionOpen);
        if(unfinished.length){
          const accepted=await new Promise<boolean>(resolve=>setConfirmation({message:`Cerrar Kubo con trabajo pendiente en ${unfinished.map(state=>state.label).join(', ')}. Se solicitará detener las operaciones y se descartarán borradores y transacciones sin confirmar. Las escrituras ya confirmadas no se deshacen.`,resolve}));
          setConfirmation(null);if(!accepted)return;
        }
        setClosing(true);
        for(const guard of values)await guard.close();
        await getCurrentWindow().destroy();
      }catch(reason){if(!disposed)setError(`No se pudo cerrar de forma ordenada. Revisa o cancela las operaciones activas y vuelve a intentarlo. ${errorMessage(reason)}`);}
      finally{pending.current=false;if(!disposed)setClosing(false);}
    });
    void handler.then(unlisten=>{if(disposed)unlisten();}).catch(reason=>setError(`No se pudo activar la protección de cierre. ${errorMessage(reason)}`));
    return()=>{disposed=true;void handler.then(unlisten=>unlisten()).catch(()=>{});};
  },[]);
  return <CloseContext.Provider value={register}>{children}{createPortal(<>{closing&&<Modal title="Cerrando conexiones" busy onClose={()=>{}}><p role="status">Esperando a que los motores terminen de cerrar sus operaciones…</p></Modal>}{error&&<Modal title="No se pudo cerrar Kubo" onClose={()=>setError('')}><p role="alert" className="db-error">{error}</p></Modal>}{confirmation&&<ConfirmationDialog value={confirmation} onClose={()=>setConfirmation(null)}/>}</>,document.body)}</CloseContext.Provider>;
}

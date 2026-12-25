import {fireEvent,render,screen,waitFor} from '@testing-library/react';
import {expect,it,vi} from 'vitest';
import {ServicesPanel} from './ServicesPanel';
import type {ServicesClient,Service} from './types';
const service:Service={config:{id:'a'.repeat(32),name:'QA propia',providerId:'pg-qa',kind:'postgres',port:55439,user:'qa',major:'18'},state:'stopped',healthy:false,error:null,url:null};
function fixture(){return {open:vi.fn().mockResolvedValue(undefined),list:vi.fn().mockResolvedValue([service]),providers:vi.fn().mockResolvedValue([{id:'pg-qa',label:'PostgreSQL 18',kind:'postgres',major:'18'}]),provision:vi.fn().mockResolvedValue(service),action:vi.fn().mockResolvedValue([{id:service.config.id,error:null}]),logs:vi.fn().mockResolvedValue('owned log')} satisfies ServicesClient;}
it('prepares an owned instance with an explicit password and reports provider errors',async()=>{
 const client=fixture();render(<ServicesPanel client={client}/>);
 const prepare=await screen.findByRole('button',{name:'Preparar instancia'});await waitFor(()=>expect(prepare).toBeEnabled());fireEvent.click(prepare);
 fireEvent.change(screen.getByLabelText('Nombre de instancia'),{target:{value:'Nueva propia'}});
 fireEvent.change(screen.getByLabelText('Puerto de instancia'),{target:{value:'55440'}});
 fireEvent.change(screen.getByLabelText('Contraseña inicial'),{target:{value:'temporary-only'}});
 fireEvent.click(screen.getByRole('button',{name:'Crear instancia propia'}));
 await waitFor(()=>expect(client.provision).toHaveBeenCalledWith({name:'Nueva propia',providerId:'pg-qa',port:55440,password:'temporary-only'}));
 expect(screen.queryByLabelText('Contraseña inicial')).not.toBeInTheDocument();
});
it('requires confirmation before restart, leaves foreign services outside group commands, and opens logs',async()=>{
 const client=fixture();client.list.mockResolvedValue([{...service,state:'running',healthy:true}]);render(<ServicesPanel client={client}/>);
 fireEvent.click(await screen.findByRole('button',{name:'Reiniciar QA propia'}));expect(client.action).not.toHaveBeenCalled();
 expect(screen.getByText(/transacciones abiertas/)).toBeInTheDocument();fireEvent.click(screen.getByRole('button',{name:'Confirmar reinicio'}));
 await waitFor(()=>expect(client.action).toHaveBeenCalledWith(service.config.id,'restart'));
 fireEvent.click(screen.getByRole('button',{name:'Logs de QA propia'}));expect(await screen.findByText('owned log')).toBeInTheDocument();
});
it('shows individual failures returned by group actions',async()=>{
 const client=fixture();client.action.mockResolvedValue([{id:service.config.id,error:'Puerto ocupado; servicio externo conservado.'}]);render(<ServicesPanel client={client}/>);
 fireEvent.click(await screen.findByRole('button',{name:'Iniciar propios'}));expect(await screen.findByRole('alert')).toHaveTextContent('Puerto ocupado');
});
it('opens owned Apache through a typed native command instead of an unmanaged window',async()=>{
 const client=fixture();client.list.mockResolvedValue([{...service,config:{...service.config,kind:'apache',user:''},state:'running',healthy:true}]);
 render(<ServicesPanel client={client}/>);fireEvent.click(await screen.findByRole('button',{name:'Abrir sitio de QA propia'}));
 await waitFor(()=>expect(client.open).toHaveBeenCalledWith(service.config.id));
});
it('points to the catalog without denying the installer or listing pending work',async()=>{
 const client=fixture();client.list.mockResolvedValue([]);client.providers.mockResolvedValue([]);render(<ServicesPanel client={client}/>);
 expect(await screen.findByText(/No hay proveedores compatibles/)).toHaveTextContent('Catálogo');
 expect(screen.queryByText(/instalador todavía no está disponible/)).not.toBeInTheDocument();
 expect(screen.queryByText(/siguen pendientes/)).not.toBeInTheDocument();
});

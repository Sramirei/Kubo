import {fireEvent,render,screen,waitFor} from '@testing-library/react';
import {expect,it,vi} from 'vitest';
import {Installer} from './Installer';
import type {InstallerClient,Snapshot,PackageView} from './types';
const component=(id:string,role:'web'|'mysql'|'postgres'):PackageView=>({package:{id,role,version:'1.0',platform:'macos',arch:'aarch64',url:'https://fixture.invalid/package.tar.gz',size:100000000,sha256:'0'.repeat(64),stripPrefix:'',license:'fixture',source:'https://fixture.invalid',maxExpanded:300000000,bundled:role==='web'},installed:false,available:true,needsPassword:role!=='web',serviceId:null,error:null});
const initial:Snapshot={needsSetup:true,destination:'/private/fixture/components',packages:[component('web','web'),component('mysql','mysql'),component('postgres','postgres')],job:null,unavailable:null};
function client():InstallerClient{return {snapshot:vi.fn().mockResolvedValue(initial),start:vi.fn().mockResolvedValue({...initial,needsSetup:false,job:{id:'job',status:'running',steps:[{componentId:'web',phase:'downloading',bytes:200,total:1000,serviceId:null,error:null,note:null}]}}),cancel:vi.fn().mockResolvedValue({...initial,job:{id:'job',status:'cancelled',steps:[]}}),dismiss:vi.fn().mockResolvedValue({...initial,needsSetup:false})};}
it('shows first-launch selection and requires explicit consent before starting',async()=>{
 const api=client();render(<Installer catalog={false} query="" client={api}/>);
 const install=await screen.findByRole('button',{name:'Instalar y arrancar selección'});expect(install).toBeDisabled();
 fireEvent.change(screen.getByLabelText('Contraseña de las bases nuevas'),{target:{value:'temporary-only-pass'}});expect(install).toBeDisabled();
 fireEvent.click(screen.getByLabelText(/Acepto instalar/));fireEvent.click(install);
 await waitFor(()=>expect(api.start).toHaveBeenCalledWith({components:['web','mysql'],webPort:8088,mysqlPort:53306,postgresPort:55432,password:'temporary-only-pass',consent:true}));
 expect(await screen.findByRole('button',{name:'Cancelar instalación'})).toBeEnabled();expect(screen.queryByDisplayValue('temporary-only-pass')).not.toBeInTheDocument();
 fireEvent.click(screen.getByRole('button',{name:'Cancelar instalación'}));await waitFor(()=>expect(api.cancel).toHaveBeenCalledWith('job'));
});
it('allows deferring setup without downloading and keeps the catalog available',async()=>{
 const api=client();render(<Installer catalog={false} query="" client={api}/>);fireEvent.click(await screen.findByRole('button',{name:'Más tarde'}));await waitFor(()=>expect(api.dismiss).toHaveBeenCalled());expect(api.start).not.toHaveBeenCalled();await waitFor(()=>expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
});
it('reports an invalid native response without fabricated components',async()=>{
 const api={snapshot:vi.fn().mockResolvedValue(null)} as unknown as InstallerClient;render(<Installer catalog query="" client={api}/>);expect(await screen.findByRole('alert')).toHaveTextContent('respuesta');expect(screen.queryByRole('button',{name:'Instalar y arrancar selección'})).not.toBeInTheDocument();
});
it('retains a partial failure and allows choosing another port for recovery',async()=>{
 const api=client();api.snapshot=vi.fn().mockResolvedValue({...initial,needsSetup:false,job:{id:'failed',status:'error',steps:[{componentId:'mysql',phase:'error',bytes:0,total:0,serviceId:null,error:'Instancia fallida conservada; puerto 53306 reservado. Elige otro puerto.',note:null}]}});
 render(<Installer catalog query="" client={api}/>);
 expect(await screen.findByText(/puerto 53306 reservado/)).toBeVisible();
 const port=screen.getByLabelText('Puerto de MySQL');expect(port).toBeEnabled();fireEvent.change(port,{target:{value:'53307'}});expect(port).toHaveValue(53307);
});
it('shows the actual port of an existing instance and never requests a replacement password',async()=>{
 const api=client();api.snapshot=vi.fn().mockResolvedValue({...initial,needsSetup:false,packages:[{...component('mysql','mysql'),installed:true,needsPassword:false,serviceId:'own',servicePort:53444}]});
 render(<Installer catalog query="" client={api}/>);
 expect(await screen.findByLabelText('Puerto de MySQL')).toHaveValue(53444);expect(screen.getByLabelText('Puerto de MySQL')).toBeDisabled();expect(screen.queryByLabelText('Contraseña de las bases nuevas')).not.toBeInTheDocument();
});

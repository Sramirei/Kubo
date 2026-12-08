import {fireEvent,render,screen,waitFor,within} from '@testing-library/react';
import {expect,it,vi} from 'vitest';
import {EnvironmentInbox} from './EnvironmentInbox';
import type {AgentsClient,Operation} from './types';

const plan:Operation={id:'p1',operationId:null,clientId:'c',agent:'Codex',project:'Proyecto · Tienda',action:'apply',status:'awaitingApproval',
 runtime:{script:'dev',port:5173,starts:true,argv:['/opt/node/bin/node','vite.mjs','--port','5173'],files:['package.json','vite.config.mjs']},
 domain:{name:'tienda.localhost',port:8088,type:'proxy',folder:'/home/qa/tienda',creates:true},
 stops:[],steps:[],url:null,error:null,detail:null};
const stop:Operation={...plan,id:'p2',action:'stop',runtime:null,domain:null,stops:['tienda.localhost']};
function setup(items:Operation[],decide=vi.fn().mockResolvedValue(undefined)){
 const client={plan:decide} as unknown as AgentsClient;const changed=vi.fn();
 const view=render(<EnvironmentInbox items={items} client={client} onChanged={changed}/>);
 return {client,changed,decide,view};
}

it('shows the exact target, command and changes before deciding',()=>{
 setup([plan]);
 const card=screen.getByRole('article',{name:'Plan de Codex para Proyecto · Tienda'});
 // Un argumento por línea: una ruta con espacios no se confunde con dos argumentos.
 expect(card.querySelector('pre')?.textContent).toBe('/opt/node/bin/node\nvite.mjs\n--port\n5173');
 expect(within(card).getByText(/Iniciar el script «dev» en el puerto 5173/)).toBeVisible();
 expect(within(card).getByText(/Crear y publicar el dominio tienda\.localhost:8088 \(proxy\)/)).toBeVisible();
 expect(within(card).getByText(/\/home\/qa\/tienda/)).toBeVisible();
 expect(within(card).getByText(/package\.json, vite\.config\.mjs/)).toBeVisible();
 // Un dominio nuevo se aprueba cada vez: no se ofrece recordar.
 expect(within(card).queryByRole('checkbox')).toBeNull();
});

it('approves only after a click and can remember an unchanged recipe',async()=>{
 const {decide,changed}=setup([{...plan,domain:{...plan.domain!,creates:false}}]);
 expect(decide).not.toHaveBeenCalled();
 fireEvent.click(screen.getByRole('checkbox',{name:/No volver a preguntar/}));
 fireEvent.click(screen.getByRole('button',{name:'Aprobar plan de Codex'}));
 await waitFor(()=>expect(decide).toHaveBeenCalledWith('p1',true,true));
 await waitFor(()=>expect(changed).toHaveBeenCalled());
});

it('rejects a stop plan without offering to remember it',async()=>{
 const {decide}=setup([stop]);
 expect(screen.getByText(/Detener el entorno del proyecto/)).toBeVisible();
 expect(screen.getByText(/Detener el dominio tienda\.localhost/)).toBeVisible();
 expect(screen.queryByRole('checkbox')).toBeNull();
 fireEvent.click(screen.getByRole('button',{name:'Rechazar plan de Codex'}));
 await waitFor(()=>expect(decide).toHaveBeenCalledWith('p2',false,false));
});

it('reports results, partial failures and a decision that no longer applies',async()=>{
 const failed:Operation={...plan,id:'p3',operationId:'o3',status:'error',steps:['runtimeStarted','domainCreated','compensationFailed'],error:'Falló y quedaron cambios sin revertir. Revisa Kubo.',detail:'Puerto 8088 ocupado'};
 const approved:Operation={...plan,id:'p4',status:'approved'};
 const decide=vi.fn().mockRejectedValue('El plan ya no está pendiente.');
 setup([failed,approved,plan],decide);
 expect(screen.getByText('Falló y quedaron cambios sin revertir. Revisa Kubo.')).toBeVisible();
 expect(screen.getByText('Puerto 8088 ocupado')).toBeInTheDocument();
 expect(screen.getByText(/Proyecto iniciado → Dominio creado → No se pudo revertir un paso/)).toBeInTheDocument();
 expect(screen.getByText(/Aprobado: falta que el agente lo aplique/)).toBeInTheDocument();
 fireEvent.click(screen.getByRole('button',{name:'Aprobar plan de Codex'}));
 expect(await screen.findByRole('alert')).toHaveTextContent('ya no está pendiente');
});

it('says when nothing is waiting',()=>{
 setup([]);
 expect(screen.getByText('No hay planes pendientes de aprobación.')).toBeVisible();
});

it('keeps older running operations visible when recent history grows',()=>{
 const running:Operation={...plan,id:'active',agent:'Agente activo',status:'running'};
 const recent=Array.from({length:25},(_,i):Operation=>({...plan,id:`done-${i}`,agent:`Finalizado ${i}`,status:'complete'}));
 setup([running,...recent]);
 expect(screen.getByText('Agente activo · Preparar Proyecto · Tienda')).toBeVisible();
 expect(screen.getByText('En curso')).toBeVisible();
});

it('labels a historical URL without claiming current availability',()=>{
 setup([{...plan,status:'complete',url:'http://tienda.localhost:8088/'}]);
 fireEvent.click(screen.getByText('Planes decididos y operaciones (1)'));
 expect(screen.queryByText(/Disponible en/)).not.toBeInTheDocument();
 expect(screen.getByText(/URL usada por la operación/)).toBeVisible();
});

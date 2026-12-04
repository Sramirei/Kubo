import {fireEvent,render,screen,waitFor} from '@testing-library/react';
import {expect,it,vi} from 'vitest';
import {AgentSettings} from './AgentSettings';
import type {AgentsClient,Snapshot} from './types';
const empty:Snapshot={enabled:false,clients:[],proposals:[],activity:[]};
it('activates MCP and grants only selected resources without exporting a token',async()=>{
 const client={snapshot:vi.fn().mockResolvedValue(empty),enable:vi.fn().mockResolvedValue({...empty,enabled:true}),available:vi.fn().mockResolvedValue([{selection:{kind:'table',connectionId:'qa',schema:'public',table:'selected'},label:'public.selected'}]),create:vi.fn().mockResolvedValue({...empty,enabled:true,clients:[{id:'id',name:'Codex',environment:false,proposals:true,resources:[],lastSeen:null}]}),configuration:vi.fn().mockResolvedValue({json:'{"mcpServers":{}}',toml:'[mcp_servers.kubo]'}),revoke:vi.fn().mockResolvedValue({...empty,enabled:true}),proposal:vi.fn()} satisfies AgentsClient;
 render(<AgentSettings client={client}/>);fireEvent.click(await screen.findByRole('button',{name:'Activar MCP'}));
 fireEvent.change(await screen.findByLabelText('Nombre del cliente'),{target:{value:'Codex'}});
 fireEvent.click(await screen.findByLabelText('public.selected'));fireEvent.click(screen.getByRole('button',{name:'Autorizar cliente'}));
 await waitFor(()=>expect(client.create).toHaveBeenCalledWith({name:'Codex',environment:false,proposals:true,selections:[{kind:'table',connectionId:'qa',schema:'public',table:'selected'}]}));
 fireEvent.click(await screen.findByRole('button',{name:'Ver configuración de Codex'}));expect(await screen.findByLabelText('Configuración JSON')).toHaveValue('{"mcpServers":{}}');
 fireEvent.click(screen.getByRole('button',{name:'Revocar Codex'}));await waitFor(()=>expect(client.revoke).toHaveBeenCalledWith('id'));
});
it('reports malformed native snapshots without crashing',async()=>{
 const client={snapshot:vi.fn().mockResolvedValue(null)} as unknown as AgentsClient;
 render(<AgentSettings client={client}/>);expect(await screen.findByRole('alert')).toHaveTextContent('respuesta');
});

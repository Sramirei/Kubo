import { StrictMode } from 'react';
import { fireEvent,render,screen,waitFor } from '@testing-library/react';
import { expect,it,vi } from 'vitest';
import { DatabaseWorkspace } from './DatabaseWorkspace';
import type { DatabaseClient } from './types';
function api():DatabaseClient {return {
 profiles:vi.fn().mockResolvedValue([{id:'saved',name:'Guardada',host:'127.0.0.1',port:5432,database:'prueba',user:'qa',autoConnect:true}]),
 reconnectProfile:vi.fn().mockResolvedValue({id:'restored',name:'Guardada',host:'127.0.0.1',port:5432,database:'prueba',user:'qa',version:'18'}),
 catalog:vi.fn().mockResolvedValue([{schema:'public',name:'usuarios',kind:'r'}]),serverCatalog:vi.fn().mockResolvedValue({databases:[],schemas:['public']}),disconnect:vi.fn().mockResolvedValue(undefined),
} as unknown as DatabaseClient;}
it('restores saved connections once in StrictMode without requesting or rendering passwords',async()=>{
 const client=api();render(<StrictMode><DatabaseWorkspace client={client} query=""/></StrictMode>);
 await screen.findByRole('button',{name:'public.usuarios'});
 expect(client.reconnectProfile).toHaveBeenCalledTimes(1);
 expect(client.reconnectProfile).toHaveBeenCalledWith('saved');
 expect(screen.queryByLabelText('Contraseña')).not.toBeInTheDocument();
});
it('shows a failed automatic connection and allows explicit retry without a loop',async()=>{
 const client=api();vi.mocked(client.reconnectProfile).mockRejectedValueOnce('El llavero está bloqueado');
 render(<DatabaseWorkspace client={client} query=""/>);
 expect(await screen.findByText('El llavero está bloqueado')).toBeInTheDocument();
 expect(client.reconnectProfile).toHaveBeenCalledTimes(1);
 fireEvent.click(screen.getByRole('button',{name:/Guardada.*127/}));
 await screen.findByRole('button',{name:'public.usuarios'});
 await waitFor(()=>expect(client.reconnectProfile).toHaveBeenCalledTimes(2));
});
it('does not claim there are no connections when saved profiles cannot be read',async()=>{
 const client=api();vi.mocked(client.profiles).mockRejectedValue('Perfiles dañados');
 render(<DatabaseWorkspace client={client} query=""/>);
 expect(await screen.findByText('Perfiles dañados')).toBeInTheDocument();
 expect(screen.getByText('No se pudieron leer las conexiones guardadas')).toBeInTheDocument();
 expect(screen.queryByText('No hay conexiones')).not.toBeInTheDocument();
});

import {fireEvent,render,screen,waitFor} from '@testing-library/react';
import {expect,it,vi} from 'vitest';
import {QueryLibrary} from './QueryLibrary';
const empty={favorites:[],historyEnabled:false,history:[]};
it('saves only on explicit action and loads favorites without executing',async()=>{
  const client={read:vi.fn().mockResolvedValue({...empty,favorites:[{id:'saved',title:'Contar',engine:'postgres',query:'SELECT count(*) FROM people;'}]}),change:vi.fn().mockResolvedValue(empty)};const onUse=vi.fn();
  render(<QueryLibrary engine="postgres" query="SELECT 42;" onUse={onUse} client={client}/>);
  fireEvent.click(await screen.findByText('Favoritos e historial local'));
  expect(client.change).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button',{name:'Cargar Contar'}));expect(onUse).toHaveBeenCalledWith('SELECT count(*) FROM people;');expect(client.change).not.toHaveBeenCalled();
  fireEvent.change(screen.getByLabelText('Título del favorito'),{target:{value:'Mi consulta'}});fireEvent.click(screen.getByRole('button',{name:'Guardar consulta como favorito'}));
  await waitFor(()=>expect(client.change).toHaveBeenCalledWith({kind:'save',favorite:{id:expect.any(String),title:'Mi consulta',engine:'postgres',query:'SELECT 42;'}}));
});
it('keeps saved queries separated by engine',async()=>{const client={read:vi.fn().mockResolvedValue({...empty,favorites:[{id:'one',title:'Mongo filter',engine:'mongodb',query:'{}'}]}),change:vi.fn().mockResolvedValue(empty)};render(<QueryLibrary engine="sqlite" query="SELECT 1;" onUse={()=>{}} client={client}/>);fireEvent.click(await screen.findByText('Favoritos e historial local'));expect(screen.queryByRole('button',{name:'Cargar Mongo filter'})).not.toBeInTheDocument();});

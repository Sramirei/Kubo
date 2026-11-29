import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { RecordEditor } from './RecordEditor';
import { ConnectionDialog } from './ConnectionDialog';
import type { DatabaseClient, ColumnInfo } from './types';
const columns: ColumnInfo[] = [
 { name:'id',dataType:'bigint',nullable:false,defaultValue:'identity',primaryKey:true,generated:false,typeSql:'int8' },
 { name:'nombre',dataType:'text',nullable:false,defaultValue:null,primaryKey:false,generated:false,typeSql:'text' },
 { name:'nota',dataType:'text',nullable:true,defaultValue:null,primaryKey:false,generated:false,typeSql:'text' },
];
describe('connection and record forms',()=>{
 it('offers explicit value modes without checkboxes and omits database defaults',()=>{
  const save=vi.fn().mockResolvedValue(undefined);
  render(<RecordEditor columns={columns} row={null} mode="insert" busy={false} onSave={save} onClose={()=>{}}/>);
  expect(screen.queryAllByRole('checkbox')).toHaveLength(0);
  fireEvent.change(screen.getByLabelText('nombre'),{target:{value:'Ana'}});
  fireEvent.change(screen.getByLabelText('Modo de nota'),{target:{value:'null'}});
  fireEvent.click(screen.getByRole('button',{name:'Guardar cambios'}));
  expect(save).toHaveBeenCalledWith({nombre:'Ana',nota:null});
 });
 it('keeps empty text distinct from NULL',()=>{
  const save=vi.fn().mockResolvedValue(undefined);
  render(<RecordEditor columns={columns} row={null} mode="insert" busy={false} onSave={save} onClose={()=>{}}/>);
  fireEvent.change(screen.getByLabelText('nombre'),{target:{value:'Ana'}});
  fireEvent.change(screen.getByLabelText('Modo de nota'),{target:{value:'value'}});
  fireEvent.click(screen.getByRole('button',{name:'Guardar cambios'}));
  expect(save).toHaveBeenCalledWith({nombre:'Ana',nota:''});
 });
 it('opens the engine selector and explains unsupported engines and remote hosts',()=>{
  render(<ConnectionDialog client={{} as DatabaseClient} onConnected={()=>{}} onClose={()=>{}}/>);
  expect(screen.getByLabelText('Motor')).toBeEnabled();
  expect(screen.getByRole('option',{name:/MySQL/})).toBeDisabled();
  expect(screen.getByText(/remotos.*todavía/i)).toBeInTheDocument();
 });
});

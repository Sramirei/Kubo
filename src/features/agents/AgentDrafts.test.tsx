import {act,render,screen} from '@testing-library/react';
import {expect,it,vi} from 'vitest';
import {AgentDrafts} from './AgentDrafts';
import {openAgentProposal} from './ProposalInbox';
import type {DatabaseClient} from '../databases/types';
it('opens a separate draft without executing SQL or replacing existing text',async()=>{
 const execute=vi.fn();const client={execute} as unknown as DatabaseClient;
 render(<><textarea aria-label="Borrador anterior" defaultValue="SELECT keep_me"/><AgentDrafts client={client} blocked={false} onBusy={()=>{}} onTransaction={()=>{}} onChanged={()=>{}} confirm={async()=>true}/></>);
 act(()=>openAgentProposal({id:'proposal',clientId:'agent',agent:'Codex',connectionId:'qa',destination:'Dev / development @ 127.0.0.1:45678 / public.qa',title:'Propuesta',sql:'DROP TABLE qa',status:'opened'}));
 expect(await screen.findByLabelText('Consulta SQL')).toHaveValue('DROP TABLE qa');expect(screen.getByLabelText('Borrador anterior')).toHaveValue('SELECT keep_me');expect(execute).not.toHaveBeenCalled();expect(screen.getByText(/Destino: Dev \/ development/)).toBeVisible();
});

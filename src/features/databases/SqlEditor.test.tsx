import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { SqlEditor } from './SqlEditor';
import type { DatabaseClient, QueryOutcome } from './types';

function setup(outcome: QueryOutcome) {
  const client = { execute: vi.fn().mockResolvedValue(outcome) } as unknown as DatabaseClient;
  render(<SqlEditor client={client} connectionId="acceptance" database="Disposable" sql="SELECT 1" onSqlChange={()=>{}} onBusy={()=>{}} onTransaction={()=>{}} onSessionClosed={()=>{}} onChanged={()=>{}} />);
  fireEvent.click(screen.getByRole('button', { name: 'Ejecutar' }));
}
it('does not present unconfirmed failed-script counts as written rows', async () => {
  setup({ results: [{columns: [], rows: [], affectedRows: null}], error: 'division by zero (22012)', warning: 'Conteos no confirmados', elapsedMs: 1, transactionOpen: false, sessionClosed: false });
  expect(await screen.findByText('Conteo de filas no confirmado')).toBeVisible();
  expect(screen.getByRole('alert')).toHaveTextContent('division by zero (22012)');
  expect(screen.queryByText(/filas informadas por PostgreSQL/)).not.toBeInTheDocument();
});
it('keeps the server count for a successful result', async () => {
  setup({ results: [{columns: [], rows: [], affectedRows: 2}], error: null, warning: null, elapsedMs: 1, transactionOpen: false, sessionClosed: false });
  expect(await screen.findByText('2 filas informadas por PostgreSQL')).toBeVisible();
});

import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { BackupPanel, type BackupJob } from './BackupPanel';

const dump: BackupJob = {
  id: '1', kind: 'backup', phase: 'dumping', bytes: 128, database: 'source', error: null,
};

function props() {
  return {
    connectionId: 'session', database: 'source', busy: false, onBusy: vi.fn(),
    onRestored: vi.fn().mockResolvedValue(undefined),
    client: {
      startBackup: vi.fn().mockResolvedValue(dump),
      startRestore: vi.fn().mockResolvedValue(null),
      backupStatus: vi.fn().mockResolvedValue({ ...dump, phase: 'completed', bytes: 4096 }),
      cancelBackup: vi.fn().mockResolvedValue({ ...dump, phase: 'cancelling' }),
    },
  };
}

describe('PostgreSQL backups', () => {
  it('shows real byte counts and releases the workspace when the backup completes', async () => {
    const p = props();
    render(<BackupPanel {...p} />);
    fireEvent.click(screen.getByRole('button', { name: 'Guardar respaldo…' }));
    expect(await screen.findByText(/128 bytes/)).toBeInTheDocument();
    expect(p.client.startBackup).toHaveBeenCalledWith('session');
    await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent(/Respaldo guardado.*bytes/));
    expect(p.onBusy.mock.calls).toEqual([[true], [false]]);
  });

  it('requires the matching new name and refreshes the catalog on restore success', async () => {
    const p = props();
    const restored: BackupJob = { ...dump, kind: 'restore', phase: 'restoring', bytes: null, database: 'new copy' };
    p.client.startRestore.mockResolvedValue(restored);
    p.client.backupStatus.mockResolvedValue({ ...restored, phase: 'completed' });
    render(<BackupPanel {...p} />);
    const target = screen.getByLabelText('Nombre de la base nueva');
    const confirmation = screen.getByLabelText('Repite el nombre para confirmar');
    const button = screen.getByRole('button', { name: 'Elegir respaldo y restaurar…' });
    fireEvent.change(target, { target: { value: 'source' } });
    fireEvent.change(confirmation, { target: { value: 'source' } });
    expect(button).toBeDisabled();
    fireEvent.change(target, { target: { value: 'new copy' } });
    expect(button).toBeDisabled();
    fireEvent.change(confirmation, { target: { value: 'new copy' } });
    fireEvent.click(button);
    await waitFor(() => expect(p.client.startRestore).toHaveBeenCalledWith('session', 'new copy', 'new copy'));
    await waitFor(() => expect(p.onRestored).toHaveBeenCalledOnce());
    expect(screen.getByRole('status')).toHaveTextContent('Base restaurada: new copy');
  });

  it('releases the workspace when the user closes the file picker', async () => {
    const p = props();
    p.client.startBackup.mockResolvedValue(null);
    render(<BackupPanel {...p} />);
    fireEvent.click(screen.getByRole('button', { name: 'Guardar respaldo…' }));
    await waitFor(() => expect(p.onBusy.mock.calls).toEqual([[true], [false]]));
    expect(p.client.backupStatus).not.toHaveBeenCalled();
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Guardar respaldo…' })).toBeEnabled();
  });

  it('cancels the native job and keeps the workspace busy until confirmed', async () => {
    const p = props();
    p.client.backupStatus.mockResolvedValue({ ...dump, phase: 'cancelled' });
    render(<BackupPanel {...p} />);
    fireEvent.click(screen.getByRole('button', { name: 'Guardar respaldo…' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Cancelar operación' }));
    await waitFor(() => expect(p.client.cancelBackup).toHaveBeenCalledWith('1'));
    expect(p.onBusy.mock.calls).toEqual([[true]]);
    await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent('Operación cancelada'));
    expect(p.onBusy.mock.calls).toEqual([[true], [false]]);
  });
});

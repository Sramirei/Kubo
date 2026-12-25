import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { Projects } from './Projects';
import { projectsClient } from './client';
import type { ProjectsClient, ProjectView } from './client';

const saved: ProjectView = { id: 'a1', name: 'Tienda', path: '/work/shop', technology: '', startCommand: 'npm run dev', notes: '', technologies: ['PHP'], available: true };
function fixture(): ProjectsClient {
  return {
    list: vi.fn(async () => []), save: vi.fn(async () => [saved]), remove: vi.fn(async () => []),
    pickFolder: vi.fn(async () => '/work/shop'),
  };
}

it('registers a folder, offers a domain and removes only the reference after confirming', async () => {
  const client = fixture(); const onDomain = vi.fn();
  render(<Projects client={client} onDomain={onDomain} />);
  await screen.findByText(/Todavía no has agregado proyectos/);
  fireEvent.click(screen.getByRole('button', { name: 'Agregar proyecto' }));
  fireEvent.change(screen.getByLabelText('Nombre'), { target: { value: 'Tienda' } });
  fireEvent.click(screen.getByRole('button', { name: 'Elegir' }));
  await waitFor(() => expect(screen.getByPlaceholderText('/ruta/al/proyecto')).toHaveValue('/work/shop'));
  fireEvent.change(screen.getByLabelText('Comando de arranque'), { target: { value: 'npm run dev' } });
  fireEvent.click(screen.getByRole('button', { name: 'Guardar proyecto' }));
  await screen.findByText('PHP');
  expect(client.save).toHaveBeenCalledWith(expect.objectContaining({ id: '', name: 'Tienda', path: '/work/shop' }));
  fireEvent.click(screen.getByRole('button', { name: 'Crear dominio' }));
  expect(onDomain).toHaveBeenCalledWith('/work/shop');
  fireEvent.click(screen.getByRole('button', { name: 'Quitar Tienda' }));
  expect(client.remove).not.toHaveBeenCalled();
  expect(screen.getByText(/la carpeta y sus archivos se conservan/)).toBeVisible();
  fireEvent.click(screen.getByRole('button', { name: 'Quitar del registro' }));
  await screen.findByText(/Todavía no has agregado proyectos/);
});

it('does not invent projects outside the desktop app', async () => {
  await expect(projectsClient.list()).rejects.toThrow('Abre Kubo como aplicación de escritorio');
});

it('does not present a failed read as an empty registry and retries', async () => {
  const client = fixture();
  vi.mocked(client.list).mockRejectedValueOnce(new Error('Registro dañado.')).mockResolvedValue([saved]);
  render(<Projects client={client} onDomain={vi.fn()} />);
  expect(await screen.findByRole('alert')).toHaveTextContent('Registro dañado.');
  expect(screen.queryByText(/Todavía no has agregado proyectos/)).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: 'Reintentar' }));
  expect(await screen.findByText('Tienda')).toBeVisible();
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
});

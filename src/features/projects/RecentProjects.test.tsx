import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { RecentProjects } from './RecentProjects';
import type { ProjectView } from './client';

const project = (name: string, available = true): ProjectView => ({ id: name, name, path: `/work/${name}`, technology: '', startCommand: '', notes: '', technologies: [], available });

it('shows the last registered projects first and opens the registry', async () => {
  const onOpen = vi.fn();
  render(<RecentProjects client={{ list: async () => [project('uno'), project('dos'), project('tres'), project('cuatro', false)] }} onOpen={onOpen} />);
  await screen.findByText('cuatro');
  expect(screen.getAllByRole('heading', { level: 3 }).map(item => item.textContent)).toEqual(['cuatro', 'tres', 'dos']);
  expect(screen.getByText('La carpeta no está disponible')).toBeVisible();
  expect(screen.queryByText(/Registra tus carpetas/)).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: /Ver proyectos/ }));
  expect(onOpen).toHaveBeenCalledOnce();
});

it('invites to register folders only after a successful empty read', async () => {
  render(<RecentProjects client={{ list: async () => [] }} onOpen={() => {}} />);
  expect(await screen.findByText(/Registra tus carpetas/)).toBeVisible();
});

it('reports a failed read instead of an empty registry', async () => {
  render(<RecentProjects client={{ list: async () => { throw new Error('Registro dañado.'); } }} onOpen={() => {}} />);
  expect(await screen.findByRole('alert')).toHaveTextContent('Registro dañado.');
  expect(screen.queryByText(/Registra tus carpetas/)).not.toBeInTheDocument();
});

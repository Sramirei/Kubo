import { invoke, isTauri } from '@tauri-apps/api/core';

export interface Project { id: string; name: string; path: string; technology: string; startCommand: string; notes: string }
export interface ProjectView extends Project { technologies: string[]; available: boolean }
export interface ProjectsClient {
  list(): Promise<ProjectView[]>;
  save(project: Project): Promise<ProjectView[]>;
  remove(id: string): Promise<ProjectView[]>;
  pickFolder(): Promise<string | null>;
}
async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) throw new Error('Abre Kubo como aplicación de escritorio para registrar proyectos.');
  return invoke<T>(command, args);
}
export const projectsClient: ProjectsClient = {
  list: () => call('project_list'),
  save: project => call('project_save', { project }),
  remove: id => call('project_remove', { id }),
  pickFolder: () => call('domain_pick_project'),
};

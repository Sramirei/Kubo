import { invoke, isTauri } from '@tauri-apps/api/core';

export interface RuntimeInput { script: string; providerId: string; port: number; proxy: { domain: string; port: number } | null }
export interface RuntimePlan { projectId: string; input: RuntimeInput; revision: string; argv: string[]; node: string; npm: string; reviewedFiles: string[] }
export interface RuntimeInspection { projectId: string; scripts: { name: string; command: string; supported: boolean; reason: string | null }[]; providers: { id: string; node: string; npm: string; nodeVersion: string; npmVersion: string }[]; reason: string | null }
export interface RuntimeStatus { projectId: string; state: 'stopped' | 'starting' | 'ready' | 'stopping' | 'error' | 'uncertain'; url: string | null; error: string | null; recipe: RuntimePlan | null }
export interface RuntimeClient {
  inspect(id: string): Promise<RuntimeInspection>;
  preview(id: string, input: RuntimeInput): Promise<RuntimePlan>;
  start(id: string, input: RuntimeInput, revision: string, consent: boolean): Promise<RuntimeStatus>;
  status(id: string): Promise<RuntimeStatus>;
  stop(id: string): Promise<RuntimeStatus>;
  logs(id: string): Promise<string>;
  open(id: string): Promise<void>;
  release(id: string, consent: boolean): Promise<RuntimeStatus>;
}
async function call<T>(command: string, args: Record<string, unknown>): Promise<T> {
  if (!isTauri()) throw new Error('Abre Kubo como aplicación de escritorio para ejecutar proyectos.');
  return invoke<T>(`project_runtime_${command}`, args);
}
export const runtimeClient: RuntimeClient = {
  inspect: id => call('inspect', { id }), preview: (id, input) => call('preview', { id, input }),
  start: (id, input, revision, consent) => call('start', { id, input, revision, consent }),
  status: id => call('status', { id }), stop: id => call('stop', { id }),
  logs: id => call('logs', { id }), open: id => call('open', { id }),
  release: (id, consent) => call('release', { id, consent }),
};

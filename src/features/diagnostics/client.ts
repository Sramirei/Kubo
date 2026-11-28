import { invoke, isTauri } from '@tauri-apps/api/core';
import type { EnvironmentReport } from './types';

export async function inspectEnvironment(): Promise<EnvironmentReport> {
  if (!isTauri()) {
    throw new Error('Abre Kubo como aplicación de escritorio para revisar los servicios de tu equipo. Esta vista web no tiene acceso al sistema.');
  }
  return invoke<EnvironmentReport>('inspect_environment');
}

import { invoke, isTauri } from '@tauri-apps/api/core';
import type { DomainsClient } from './types';
async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) throw new Error('Abre Kubo como aplicación de escritorio para gestionar dominios locales.');
  return invoke<T>(command, args);
}
export const domainsClient: DomainsClient = {
  phpSettings: domain => call('domain_php_settings', { domain }),
  savePhpSettings: (domain, settings) => call('domain_save_php_settings', { domain, settings }),
  providers: () => call('domain_providers'),
  list: () => call('domain_list'),
  create: input => call('domain_create', { input }),
  update: (domain, input) => call('domain_update', { domain, input }),
  detect: () => call('domain_detect'),
  start: domain => call('domain_start', { domain }),
  stop: domain => call('domain_stop', { domain }),
  remove: domain => call('domain_remove', { domain }),
  logs: domain => call('domain_logs', { domain }),
  resolutionPlan: domain => call('domain_resolution_plan', { domain }),
  applyResolution: (domain, action, revision) => call('domain_resolution_apply', { domain, action, revision }),
  open: domain=>call('domain_open',{domain}),
  pickProject: () => call('domain_pick_project'),
};

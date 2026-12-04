import { invoke, isTauri } from '@tauri-apps/api/core';
import type { DatabaseClient } from './types';
import type { BackupClient } from './BackupPanel';
import type { AdminClient } from './AdministrationPanel';
async function call<T>(command: string, args: Record<string, unknown>): Promise<T> {
  if (!isTauri()) throw new Error('Abre Kubo como aplicación de escritorio para conectar a una base de datos.');
  return invoke<T>(command, args);
}
export const databaseClient: DatabaseClient = {
  connect: input => call('db_connect', { input }),
  serverCatalog: id => call('db_server_catalog',{id}),
  switchDatabase: (id,database) => call('db_switch_database',{id,database}),
  databaseOperation: input => call('db_database_operation',{input}),
  rememberConnection: (id,profileId) => call('db_remember_connection',{id,profileId}),
  reconnectProfile: id => call('db_reconnect_profile',{id}),
  profiles: () => call('db_profiles',{}),
  saveProfile: profile => call('db_save_profile',{profile}),
  removeProfile: id => call('db_remove_profile',{id}),
  disconnect: id => call('db_disconnect', { id }),
  catalog: id => call('db_catalog', { id }),
  structureCatalog:(connectionId,table)=>call('db_structure_catalog',{connectionId,table}),
  structureOperation:input=>call('db_structure_operation',{input}),
  describe: (id, table) => call('db_describe', { id, table }),
  read: input => call('db_read', { input }),
  mutate: input => call('db_mutate', { input }),
  execute: input => call('db_execute', { input }),
  cancel: (id, operationId) => call('db_cancel', { id, operationId }),
  exportCsv: (id, table) => call('db_export_csv', { id, table }),
  previewImport: input => call('db_preview_import', { input }),
  importCsv: input => call('db_import_csv', { input }),
  tableOperation: input => call('db_table_operation', { input }),
};
export const errorMessage = (error: unknown) => typeof error === 'string' ? error : error instanceof Error ? error.message : 'No se pudo completar la operación. Intenta de nuevo.';
export const quoteIdentifier = (name: string) => `"${name.replaceAll('"', '""')}"`;
export const qualifiedName = (table: { schema: string; name: string }) => `${quoteIdentifier(table.schema)}.${quoteIdentifier(table.name)}`;

export const databaseBackupClient: BackupClient = {
  startBackup: id => call('db_backup_start', { id }),
  startRestore: (id, target, confirmation) => call('db_restore_start', { id, target, confirmation }),
  backupStatus: jobId => call('db_backup_status', { jobId }),
  cancelBackup: jobId => call('db_backup_cancel', { jobId }),
};

export const databaseAdminClient: AdminClient = {
  roles: id => call('db_roles',{id}),
  objects: id => call('db_programmable_objects',{id}),
  relations: id => call('db_relation_graph',{id}),
  operation: (id,action,confirmation) => call('db_admin_operation',{id,action,confirmation}),
};

import { invoke, isTauri } from '@tauri-apps/api/core';

export interface SqliteConnection {
  id: string;
  path: string;
  name: string;
  readOnly: boolean;
}
export type SqliteProfile = SqliteConnection;
export interface SqliteObject {
  name: string;
  kind: 'table' | 'view' | 'virtual';
  withoutRowid: boolean;
  strict: boolean;
}
export interface SqliteColumn {
  name: string;
  declaredType: string;
  notNull: boolean;
  defaultSql: string | null;
  primaryKeyOrder: number;
  hidden: number;
}
export interface SqliteIndex {
  name: string;
  unique: boolean;
  partial: boolean;
  origin: string;
  sql: string | null;
  columns: { name: string | null; position: number; descending: boolean; collation: string | null; key: boolean }[];
}
export interface SqliteStructure {
  object: SqliteObject;
  columns: SqliteColumn[];
  schemaVersion: number;
  sql: string | null;
  indexes: SqliteIndex[];
  foreignKeys: {
    id: number;
    order: number;
    referenceTable: string;
    sourceColumn: string;
    referenceColumn: string | null;
    onUpdate: string;
    onDelete: string;
  }[];
  triggers: { name: string; sql: string | null }[];
}
export type SqliteCell = { kind: 'null' } | {
  kind: 'integer' | 'real' | 'text' | 'blob' | 'textBytes';
  value: string;
};
export interface SqliteRead {
  id: string;
  object: string;
  offset: number;
  limit: number;
  filter: string | null;
  sort: string | null;
  descending: boolean;
}
export interface SqlitePage {
  columns: SqliteColumn[];
  rows: SqliteCell[][];
  schemaVersion: number;
  offset: number;
  nextOffset: number | null;
}
export interface SqliteMutation {
  id: string;
  object: string;
  schemaVersion: number;
  action: 'insert' | 'update' | 'delete';
  original?: SqliteCell[];
  values?: Record<string, SqliteCell>;
  confirmation?: string;
}
export interface SqliteQuery {
  id: string;
  operationId: string;
  sql: string;
  timeoutSeconds: number;
  schemaOnly: boolean;
  confirmation: string;
}
export interface SqliteResult {
  columns: string[];
  rows: SqliteCell[][];
  affectedRows: number | null;
  truncated: boolean;
}
export interface SqliteOutcome {
  statements: SqliteResult[];
  elapsedMs: number;
}
export interface SqliteTransfer {
  path: string;
  rows: number | null;
  bytes: number;
}
export interface SqliteClient {
  open(readOnly: boolean): Promise<SqliteConnection | null>;
  create(): Promise<SqliteConnection | null>;
  disconnect(id: string): Promise<void>;
  catalog(id: string): Promise<SqliteObject[]>;
  describe(id: string, object: string): Promise<SqliteStructure>;
  read(input: SqliteRead): Promise<SqlitePage>;
  mutate(input: SqliteMutation): Promise<number>;
  execute(input: SqliteQuery): Promise<SqliteOutcome>;
  cancel(id: string, operationId: string): Promise<void>;
  exportCsv(id: string, object: string, operationId: string): Promise<SqliteTransfer | null>;
  importCsv(id: string, object: string, typed: boolean, operationId: string): Promise<SqliteTransfer | null>;
  backup(id: string, operationId: string): Promise<SqliteTransfer | null>;
  restore(operationId: string): Promise<SqliteConnection | null>;
  cancelTransfer(operationId: string): Promise<void>;
  profiles(): Promise<SqliteProfile[]>;
  saveProfile(id: string): Promise<SqliteProfile>;
  removeProfile(profileId: string): Promise<void>;
  openProfile(profileId: string): Promise<SqliteConnection>;
}

async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!isTauri()) throw new Error('Abre Kubo como aplicación de escritorio para usar archivos SQLite.');
  return invoke<T>(command, args);
}

export const sqliteClient: SqliteClient = {
  open: readOnly => call('sqlite_open', { readOnly }),
  create: () => call('sqlite_create'),
  disconnect: id => call('sqlite_disconnect', { id }),
  catalog: id => call('sqlite_catalog', { id }),
  describe: (id, object) => call('sqlite_describe', { id, object }),
  read: input => call('sqlite_read', { input }),
  mutate: input => call('sqlite_mutate', { input }),
  execute: input => call('sqlite_execute', { input }),
  cancel: (id, operationId) => call('sqlite_cancel', { id, operationId }),
  exportCsv: (id, object, operationId) => call('sqlite_export', { id, object, operationId }),
  importCsv: (id, object, typed, operationId) => call('sqlite_import', { id, object, typed, operationId }),
  backup: (id, operationId) => call('sqlite_backup', { id, operationId }),
  restore: operationId => call('sqlite_restore', { operationId }),
  cancelTransfer: operationId => call('sqlite_cancel_transfer', { operationId }),
  profiles: () => call('sqlite_profiles'),
  saveProfile: id => call('sqlite_save_profile', { id }),
  removeProfile: profileId => call('sqlite_remove_profile', { profileId }),
  openProfile: profileId => call('sqlite_open_profile', { profileId }),
};

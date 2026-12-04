import { invoke, isTauri } from '@tauri-apps/api/core';

export interface ConnectionInput {
  host: string;
  port: number;
  username: string | null;
  password: string | null;
  authDatabase: string;
}
export type Connection = Omit<ConnectionInput, 'password'> & { id: string };
export interface Target { database: string; collection: string }
export interface CollectionInfo { name: string; kind: 'collection' | 'view' | 'timeseries'; writable: boolean }
export interface Catalog { databases: string[]; collections: CollectionInfo[] }
export interface CollectionDetails {
  validator: string;
  validationLevel: string;
  validationAction: string;
  options: string;
  writable: boolean;
  indexes: { name: string; keys: string; options: string }[];
}
export interface DocumentResult { json: string; editable: boolean; oversized: boolean }
export interface Page { documents: DocumentResult[]; nextOffset: number | null; elapsedMs: number }
interface QueryInput {
  id: string;
  target: Target;
  operationId: string;
  offset: number;
  limit: number;
  timeoutSeconds: number;
}
export interface FindInput extends QueryInput { filter: string; projection: string; sort: string }
export interface AggregateInput extends QueryInput { pipeline: string }
export interface MutationInput {
  id: string;
  target: Target;
  action: 'insert' | 'duplicate' | 'replace' | 'delete';
  document?: string;
  original?: string;
  confirmation?: string;
}
export interface AdminInput {
  id: string;
  target: Target;
  action: 'createCollection' | 'renameCollection' | 'dropCollection' | 'dropDatabase' | 'setValidator' | 'createIndex' | 'dropIndex';
  name?: string;
  json?: string;
  validationLevel?: string;
  validationAction?: string;
  unique?: boolean;
  confirmation?: string;
}
export type TransferKind = 'export' | 'import' | 'backup' | 'restore';
export interface TransferInput {
  id: string;
  target: Target;
  kind: TransferKind;
  scope?: 'collection' | 'database';
  confirmation?: string;
}
export interface TransferJob {
  id: string;
  target: Target;
  kind: TransferKind;
  phase: 'running' | 'publishing' | 'complete' | 'cancelled' | 'failed';
  documents: number;
  bytes: number;
  error: string | null;
}
export interface MongoClient {
  connect(input: ConnectionInput): Promise<Connection>;
  disconnect(id: string): Promise<void>;
  profiles(): Promise<Connection[]>;
  remember(id: string): Promise<Connection[]>;
  forget(profileId: string): Promise<Connection[]>;
  reconnect(profileId: string): Promise<Connection>;
  catalog(id: string, database?: string): Promise<Catalog>;
  describe(id: string, target: Target): Promise<CollectionDetails>;
  find(input: FindInput): Promise<Page>;
  aggregate(input: AggregateInput): Promise<Page>;
  mutate(input: MutationInput): Promise<{ affected: number; idJson: string }>;
  admin(input: AdminInput): Promise<void>;
  cancel(id: string, operationId: string): Promise<void>;
  startTransfer(input: TransferInput): Promise<TransferJob | null>;
  transferStatus(id: string, operationId: string): Promise<TransferJob>;
}

function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) return Promise.reject(new Error('Abre la aplicación de escritorio de Kubo para conectar a MongoDB.'));
  return invoke<T>(command, args);
}

export const mongoClient: MongoClient = {
  connect: input => call('mongo_connect', { input }),
  disconnect: id => call('mongo_disconnect', { id }),
  profiles: () => call('mongo_profiles'),
  remember: id => call('mongo_remember', { id }),
  forget: profileId => call('mongo_forget', { profileId }),
  reconnect: profileId => call('mongo_reconnect', { profileId }),
  catalog: (id, database) => call('mongo_catalog', { id, database }),
  describe: (id, target) => call('mongo_describe', { id, target }),
  find: input => call('mongo_find', { input }),
  aggregate: input => call('mongo_aggregate', { input }),
  mutate: input => call('mongo_mutate', { input }),
  admin: input => call('mongo_admin', { input }),
  cancel: (id, operationId) => call('mongo_cancel', { id, operationId }),
  startTransfer: input => call('mongo_transfer_start', { input }),
  transferStatus: (id, operationId) => call('mongo_transfer_status', { id, operationId }),
};

export const namespace = (target: Target) => target.collection ? `${target.database}.${target.collection}` : target.database;
export const address = (profile: Connection) => `${profile.host.includes(':') ? `[${profile.host}]` : profile.host}:${profile.port}`;
export const active = (job: TransferJob) => job.phase === 'running' || job.phase === 'publishing';

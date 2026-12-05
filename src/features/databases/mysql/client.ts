import { invoke } from '@tauri-apps/api/core';

export interface MysqlConnectionInput {
  name: string;
  host: string;
  port: number;
  database: string;
  user: string;
  password: string;
}

export interface MysqlProfile extends Omit<MysqlConnectionInput, 'password'> {
  id: string;
}

export interface MysqlConnection extends MysqlProfile {
  product: 'MySQL' | 'MariaDB';
  version: string;
}

export interface MysqlTable {
  database: string;
  name: string;
}

export interface MysqlDatabase {
  name: string;
  tables: Array<{name: string; kind: string; engine: string | null}>;
}

export type MysqlCell =
  | { kind: 'null' }
  | { kind: 'text' | 'binary' | 'integer' | 'unsigned' | 'decimal' | 'float' | 'temporal' | 'preview'; value: string };

export interface MysqlColumn {
  name: string;
  dataType: string;
  columnType: string;
  defaultValue: string | null;
  extra: string;
  nullable: boolean;
}

export interface MysqlStructure {
  kind: string;
  engine: string | null;
  columns: MysqlColumn[];
  primaryKey: string[];
  indexes: Array<{ name: string; unique: boolean; method: string; columns: Array<string | null> }>;
  constraints: Array<{
    name: string; kind: string; columns: string[];
    referencedDatabase: string | null; referencedTable: string | null; referencedColumns: string[];
    updateRule: string | null; deleteRule: string | null;
  }>;
  editable: boolean;
}

export interface MysqlPage {
  structure: MysqlStructure;
  rows: MysqlCell[][];
  nextOffset: number | null;
}

export interface MysqlRead {
  connectionId: string;
  table: MysqlTable;
  offset: number;
  limit: number;
  sort?: {column: string; descending: boolean};
  filter?: {column: string; value: MysqlCell};
}

type Fields = Record<string, MysqlCell>;

export type MysqlMutation =
  | { kind: 'insert'; values: Fields }
  | { kind: 'update'; values: Fields; original: Fields }
  | { kind: 'delete'; original: Fields; confirmation: string };

export type MysqlBasicType = 'integer' | 'bigint' | 'varchar' | 'text' | 'date' | 'datetime' | 'decimal' | 'blob';

export type MysqlDdlAction =
  | { kind: 'createDatabase' | 'dropDatabase' }
  | { kind: 'createTable' | 'dropTable' | 'truncateTable'; name: string }
  | { kind: 'renameTable'; name: string; target: string }
  | { kind: 'addColumn'; name: string; column: string; dataType: MysqlBasicType; nullable: boolean }
  | { kind: 'dropColumn'; name: string; column: string }
  | { kind: 'addIndex'; name: string; index: string; column: string; unique: boolean }
  | { kind: 'dropIndex'; name: string; index: string };

export interface MysqlQueryInput {
  connectionId: string;
  database: string | null;
  operationId: string;
  sql: string;
  timeoutSeconds: number;
}

export interface MysqlQueryOutcome {
  status: 'completed' | 'failed' | 'cancelled' | 'timeout' | 'unconfirmed';
  elapsedMs: number;
  truncated: boolean;
  error: string | null;
  results: Array<{columns: string[]; rows: MysqlCell[][]; affectedRows: string; truncated: boolean}>;
}

export interface MysqlTransferStatus {
  operationId: string;
  phase: 'selecting' | 'preparing' | 'exporting' | 'importing' | 'backingUp' | 'creatingTables' |
    'restoringData' | 'restoringObjects' | 'finalizing' | 'cancelling' | 'completed' | 'cancelled' | 'failed';
  rows: string;
  cancellable: boolean;
}

export interface MysqlAccount { user: string; host: string }
export interface MysqlUser extends MysqlAccount { current: boolean; protected: boolean }
export type MysqlPrivilege = 'select' | 'insert' | 'update' | 'delete' | 'create' | 'alter' | 'drop' | 'index' |
  'references' | 'createView' | 'showView' | 'trigger' | 'execute' | 'createRoutine' | 'alterRoutine' | 'event' |
  'createTemporaryTables' | 'lockTables';
export type MysqlUserAction =
  | { kind: 'create' | 'setPassword'; password: string }
  | { kind: 'drop' }
  | { kind: 'grant'; database: string; privileges: MysqlPrivilege[] }
  | { kind: 'revoke'; database: string };
export interface MysqlServer {
  processes: Array<{ id: string; user: string; host: string; database: string | null; command: string; seconds: string;
    state: string | null; query: string | null; own: boolean }>;
  variables: Array<[string, string]>;
  status: Array<[string, string]>;
}

export interface MysqlClient {
  users(id: string): Promise<MysqlUser[]>;
  grants(id: string, account: MysqlAccount): Promise<string[]>;
  userOperation(connectionId: string, account: MysqlAccount, action: MysqlUserAction, confirmation: string): Promise<void>;
  server(id: string): Promise<MysqlServer>;
  kill(id: string, process: string, confirmation: string): Promise<void>;
  exportSql(id: string, operationId: string, database: string): Promise<number | null>;
  importSql(id: string, operationId: string, database: string, confirmation: string): Promise<number | null>;
  connect(input: MysqlConnectionInput): Promise<MysqlConnection>;
  disconnect(id: string): Promise<void>;
  profiles(): Promise<MysqlProfile[]>;
  remember(id: string): Promise<MysqlProfile[]>;
  reconnect(profileId: string): Promise<MysqlConnection>;
  forget(profileId: string): Promise<MysqlProfile[]>;
  catalog(id: string): Promise<MysqlDatabase[]>;
  describe(id: string, table: MysqlTable): Promise<MysqlStructure>;
  read(input: MysqlRead): Promise<MysqlPage>;
  mutate(connectionId: string, table: MysqlTable, action: MysqlMutation): Promise<number>;
  execute(input: MysqlQueryInput): Promise<MysqlQueryOutcome>;
  cancel(id: string, operationId: string): Promise<void>;
  ddl(connectionId: string, database: string, action: MysqlDdlAction, confirmation: string): Promise<void>;
  exportCsv(id: string, operationId: string, table: MysqlTable): Promise<number | null>;
  importCsv(id: string, operationId: string, table: MysqlTable): Promise<number | null>;
  backup(id: string, operationId: string, database: string): Promise<number | null>;
  restore(id: string, operationId: string, database: string, confirmation: string): Promise<number | null>;
  transferStatus(id: string, operationId: string): Promise<MysqlTransferStatus | null>;
  cancelTransfer(id: string, operationId: string): Promise<void>;
}

export const mysqlClient: MysqlClient = {
  users: (id) => invoke('mysql_users', { id }),
  grants: (id, account) => invoke('mysql_grants', { id, account }),
  userOperation: (connectionId, account, action, confirmation) =>
    invoke('mysql_user_operation', { input: { connectionId, account, action, confirmation } }),
  server: (id) => invoke('mysql_server', { id }),
  kill: (id, process, confirmation) => invoke('mysql_kill', { id, process, confirmation }),
  exportSql: (id, operationId, database) => invoke('mysql_export_sql', { id, operationId, database }),
  importSql: (id, operationId, database, confirmation) => invoke('mysql_import_sql', { id, operationId, database, confirmation }),
  connect: (input) => invoke('mysql_connect', { input }),
  disconnect: (id) => invoke('mysql_disconnect', { id }),
  profiles: () => invoke('mysql_profiles'),
  remember: (id) => invoke('mysql_remember', { id }),
  reconnect: (profileId) => invoke('mysql_reconnect', { profileId }),
  forget: (profileId) => invoke('mysql_forget', { profileId }),
  catalog: (id) => invoke('mysql_catalog', { id }),
  describe: (id, table) => invoke('mysql_describe', { id, table }),
  read: (input) => invoke('mysql_read', { input }),
  mutate: (connectionId, table, action) => invoke('mysql_mutate', { input: { connectionId, table, action } }),
  execute: (input) => invoke('mysql_execute', { input }),
  cancel: (id, operationId) => invoke('mysql_cancel', { id, operationId }),
  ddl: (connectionId, database, action, confirmation) => invoke('mysql_ddl', { input: { connectionId, database, action, confirmation } }),
  exportCsv: (id, operationId, table) => invoke('mysql_export', { id, operationId, table }),
  importCsv: (id, operationId, table) => invoke('mysql_import', { id, operationId, table }),
  backup: (id, operationId, database) => invoke('mysql_backup', { id, operationId, database }),
  restore: (id, operationId, database, confirmation) => invoke('mysql_restore', { id, operationId, database, confirmation }),
  transferStatus: (id, operationId) => invoke('mysql_transfer_status', { id, operationId }),
  cancelTransfer: (id, operationId) => invoke('mysql_transfer_cancel', { id, operationId }),
};

export function cellText(cell: MysqlCell): string {
  if (cell.kind === 'null') return 'NULL';
  if (cell.kind === 'binary') return `0x${cell.value}`;
  if (cell.kind === 'preview') return `${cell.value}…`;
  return cell.value;
}

export function generated(column: MysqlColumn): boolean {
  return ['VIRTUAL GENERATED', 'STORED GENERATED', 'PERSISTENT GENERATED'].some((name) => column.extra.toUpperCase().includes(name));
}

export function isSystemDatabase(name: string): boolean {
  return ['mysql', 'information_schema', 'performance_schema', 'sys'].includes(name.toLowerCase());
}

export function valueKind(column: MysqlColumn): Exclude<MysqlCell['kind'], 'null' | 'preview'> {
  if (['bit', 'binary', 'varbinary', 'tinyblob', 'blob', 'mediumblob', 'longblob', 'geometry', 'point',
    'polygon', 'linestring', 'multipoint', 'multilinestring', 'multipolygon', 'geometrycollection', 'vector'].includes(column.dataType)) return 'binary';
  if (['tinyint', 'smallint', 'mediumint', 'int', 'bigint', 'year'].includes(column.dataType)) {
    return column.columnType.includes('unsigned') ? 'unsigned' : 'integer';
  }
  if (column.dataType === 'decimal') return 'decimal';
  if (['double', 'float'].includes(column.dataType)) return 'float';
  if (['date', 'datetime', 'time', 'timestamp'].includes(column.dataType)) return 'temporal';
  return 'text';
}

import type { StructureCatalog, StructureInput } from './StructureEditor';
export interface ConnectionInput { name: string; host: string; port: number; database: string; user: string; password: string }
export interface ConnectionInfo extends Omit<ConnectionInput, 'password'> { id: string; version: string }
export interface TableRef { schema: string; name: string }
export interface TableInfo extends TableRef { kind: string }
export interface ColumnInfo { name: string; dataType: string; nullable: boolean; defaultValue: string | null; primaryKey: boolean; generated: boolean; typeSql: string }
export interface RowIdentity { tableoid: string; ctid: string; xmin: string }
export interface Cell { value: string | null; truncated: boolean }
export interface DataRow { cells: Cell[]; identity: RowIdentity | null }
export interface DataPage { columns: ColumnInfo[]; rows: DataRow[]; offset: number; hasMore: boolean; editable: boolean }
export interface ReadInput { connectionId: string; table: TableRef; offset: number; sort: string | null; descending: boolean; filter: string }
export interface MutationInput { connectionId: string; table: TableRef; action: 'insert' | 'update' | 'delete'; values: Record<string, string | null>; identity: RowIdentity | null }
export interface QueryInput { connectionId: string; operationId: string; sql: string; timeoutSeconds: number }
export interface QueryResult { columns: string[]; rows: (string | null)[][]; affectedRows: number | null }
export interface QueryOutcome { results: QueryResult[]; error: string | null; warning: string | null; elapsedMs: number; transactionOpen: boolean; sessionClosed: boolean }
export interface DatabaseClient {
  connect(input: ConnectionInput): Promise<ConnectionInfo>;
  disconnect(id: string): Promise<void>;
  serverCatalog(id:string):Promise<ServerCatalog>;
  switchDatabase(id:string,database:string):Promise<ConnectionInfo>;
  databaseOperation(input:DatabaseOperationInput):Promise<DatabaseOperationResult>;
  profiles():Promise<ConnectionProfile[]>;
  rememberConnection(id:string,profileId:string):Promise<ConnectionProfile[]>;
  reconnectProfile(id:string):Promise<ConnectionInfo>;
  saveProfile(profile:ConnectionProfile):Promise<ConnectionProfile[]>;
  removeProfile(id:string):Promise<ConnectionProfile[]>;
  catalog(id: string): Promise<TableInfo[]>;
  structureCatalog(id:string,table:TableRef):Promise<StructureCatalog>;
  structureOperation(input:StructureInput):Promise<void>;
  describe(id: string, table: TableRef): Promise<ColumnInfo[]>;
  read(input: ReadInput): Promise<DataPage>;
  mutate(input: MutationInput): Promise<number>;
  execute(input: QueryInput): Promise<QueryOutcome>;
  cancel(id: string, operationId: string): Promise<void>;
  exportCsv(id: string, table: TableRef): Promise<ExportResult>;
  previewImport(input: CsvInput): Promise<CsvPreview>;
  importCsv(input: CsvInput): Promise<number>;
  tableOperation(input: TableOperationInput): Promise<void>;
}

export interface CsvInput { connectionId: string; table: TableRef; csv: string }
export interface CsvPreview { columns: string[]; rows: number; sample: string[][] }
export interface ExportResult { cancelled: boolean; rows: number; bytes: number }
export interface TableOperationInput { connectionId: string; table: TableRef; operation: 'rename' | 'truncate' | 'drop'; newName?: string }

export interface ConnectionProfile extends Omit<ConnectionInput, 'password'> { id: string; autoConnect?:boolean }
export interface ServerCatalog { databases: {name:string;owner:string;connectable:boolean}[]; schemas:string[] }
export interface DatabaseOperationInput {connectionId:string;database:string;operation:'rename'|'drop';newName?:string}
export interface DatabaseOperationResult {closedSessionIds:string[];error:string|null}

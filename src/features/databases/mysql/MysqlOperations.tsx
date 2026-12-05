import { useState } from 'react';
import { Modal } from '../Controls';
import { errorMessage } from '../client';
import { MysqlTransferProgress } from './MysqlTransfer';
import type { useMysqlTransfer } from './MysqlTransfer';
import type { MysqlBasicType, MysqlClient, MysqlColumn, MysqlConnection, MysqlDdlAction, MysqlTable } from './client';

type Operation = MysqlDdlAction['kind'];
const Labels: Record<Operation, string> = {
  createDatabase: 'Crear base de datos',
  dropDatabase: 'Eliminar base de datos',
  createTable: 'Crear tabla',
  renameTable: 'Renombrar tabla',
  dropTable: 'Eliminar tabla',
  truncateTable: 'Vaciar tabla',
  addColumn: 'Añadir columna',
  dropColumn: 'Eliminar columna',
  addIndex: 'Crear índice',
  dropIndex: 'Eliminar índice',
};
const Types: MysqlBasicType[] = ['integer', 'bigint', 'varchar', 'text', 'date', 'datetime', 'decimal', 'blob'];

export function MysqlDdlDialog({ client, connection, database, table, columns = [], indexes = [], operations, close, done }: {
  client: MysqlClient; connection: MysqlConnection; database?: string; table?: MysqlTable;
  columns?: MysqlColumn[]; indexes?: string[]; operations: Operation[];
  close(): void; done(message: string): void;
}) {
  const [operation, setOperation] = useState(operations[0]);
  const [name, setName] = useState('');
  const [column, setColumn] = useState(columns[0]?.name ?? '');
  const [index, setIndex] = useState(indexes[0] ?? '');
  const [dataType, setDataType] = useState<MysqlBasicType>('integer');
  const [option, setOption] = useState(false);
  const [confirmation, setConfirmation] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const db = database ?? name.trim();
  const object = table?.name ?? name.trim();
  const databaseOperation = operation === 'createDatabase' || operation === 'dropDatabase';
  const target = databaseOperation ? db : `${db}.${object}`;
  const requiresName = operation === 'createDatabase' || operation === 'createTable' ||
    operation === 'renameTable' || operation === 'addColumn' || operation === 'addIndex';
  const requiresColumn = operation === 'dropColumn' || operation === 'addIndex';
  const valid = !!db && !!target && (!requiresName || !!name.trim()) &&
    (!requiresColumn || !!column) && (operation !== 'dropIndex' || !!index) && confirmation === target;

  function action(): MysqlDdlAction {
    switch (operation) {
      case 'createDatabase': case 'dropDatabase': return { kind: operation };
      case 'createTable': case 'dropTable': case 'truncateTable': return { kind: operation, name: object };
      case 'renameTable': return { kind: operation, name: object, target: name.trim() };
      case 'addColumn': return { kind: operation, name: object, column: name.trim(), dataType, nullable: option };
      case 'dropColumn': return { kind: operation, name: object, column };
      case 'addIndex': return { kind: operation, name: object, index: name.trim(), column, unique: option };
      case 'dropIndex': return { kind: operation, name: object, index };
    }
  }

  return <Modal title="Modificar estructura" onClose={close} busy={busy}>
    <form onSubmit={async (event) => {
      event.preventDefault();
      if (!valid || busy) return;
      setBusy(true);
      setError('');
      try {
        await client.ddl(connection.id, db, action(), confirmation);
        done('Estructura actualizada.');
      } catch (failure) {
        setError(errorMessage(failure));
      } finally {
        setBusy(false);
      }
    }}>
      <div className="db-form-grid">
        <label>Operación <select value={operation} disabled={busy} onChange={(event) => {
          setOperation(event.target.value as Operation);
          setName('');
          setOption(false);
          setConfirmation('');
        }}>
          {operations.map((value) => <option key={value} value={value}>{Labels[value]}</option>)}
        </select></label>
        {requiresName && <label>{operation === 'renameTable' ? 'Nuevo nombre' : 'Nombre'} <input
          value={name} disabled={busy} maxLength={64} required onChange={(event) => setName(event.target.value)} /></label>}
        {requiresColumn && <label>Columna <select value={column} disabled={busy} required onChange={(event) => setColumn(event.target.value)}>
          {columns.map((entry) => <option key={entry.name}>{entry.name}</option>)}
        </select></label>}
        {operation === 'dropIndex' && <label>Índice <select value={index} disabled={busy} required onChange={(event) => setIndex(event.target.value)}>
          {indexes.map((entry) => <option key={entry}>{entry}</option>)}
        </select></label>}
        {operation === 'addColumn' && <label>Tipo <select value={dataType} disabled={busy} onChange={(event) => setDataType(event.target.value as MysqlBasicType)}>
          {Types.map((type) => <option key={type}>{type}</option>)}
        </select></label>}
      </div>
      {(operation === 'addColumn' || operation === 'addIndex') && <label className="mysql-check"><input type="checkbox"
        checked={option} disabled={busy} onChange={(event) => setOption(event.target.checked)} />
        {operation === 'addIndex' ? 'Índice único' : 'Permitir NULL'}
      </label>}
      <p className="db-help">Conexión {connection.name}. El DDL puede confirmar cambios de forma implícita.</p>
      {operation === 'createTable' && <p className="db-help">La tabla empieza con una clave primaria id BIGINT UNSIGNED autoincremental.</p>}
      <label className="db-confirm-input">Escribe {target || 'el nombre de destino'} para confirmar
        <input aria-label="Confirmación de destino" required autoComplete="off" value={confirmation} disabled={busy}
          onChange={(event) => setConfirmation(event.target.value)} />
      </label>
      {error && <p role="alert" className="db-error">{error}</p>}
      <div className="db-form-actions">
        <button type="button" disabled={busy} onClick={close}>Cancelar</button>
        <button className={['dropDatabase', 'dropTable', 'truncateTable', 'dropColumn', 'dropIndex'].includes(operation) ? 'db-danger' : 'db-primary'}
          disabled={busy || !valid}>{busy ? 'Aplicando…' : 'Aplicar cambio'}</button>
      </div>
    </form>
  </Modal>;
}

export function MysqlRestoreDialog({ client, connection, transfer, close, done }: {
  client: MysqlClient; connection: MysqlConnection; transfer: ReturnType<typeof useMysqlTransfer>;
  close(): void; done(message: string): void;
}) {
  const [database, setDatabase] = useState('');
  const [confirmation, setConfirmation] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const name = database.trim();
  const valid = !!name && name === confirmation;
  return <Modal title="Restaurar respaldo" onClose={close} busy={busy}>
    <form onSubmit={async (event) => {
      event.preventDefault();
      if (!valid || busy) return;
      setBusy(true);
      try {
        const restored = await transfer.start((id) => client.restore(connection.id, id, name, confirmation));
        if (restored === null) close();
        else done(`${restored} filas restauradas en ${name}.`);
      } catch (failure) {
        setError(errorMessage(failure));
      } finally {
        setBusy(false);
      }
    }}>
      <p className="db-help">Destino {connection.name}. Selecciona un respaldo de Kubo de confianza. Puede contener código SQL. Los eventos se restauran deshabilitados. Si falla, la estructura y los datos del destino nuevo pueden permanecer.</p>
      <div className="db-form-grid">
        <label>Nueva base de datos <input value={database} required maxLength={64} disabled={busy}
          onChange={(event) => setDatabase(event.target.value)} /></label>
        <label>Confirma el nombre <input value={confirmation} required disabled={busy}
          onChange={(event) => setConfirmation(event.target.value)} /></label>
      </div>
      <MysqlTransferProgress transfer={transfer} />
      {error && <p role="alert" className="db-error">{error}</p>}
      <div className="db-form-actions">
        <button type="button" disabled={busy} onClick={close}>Cancelar</button>
        <button className="db-primary" disabled={!valid || busy}>Seleccionar respaldo y restaurar</button>
      </div>
    </form>
  </Modal>;
}

export function MysqlImportSqlDialog({ client, connection, database, transfer, close, done }: {
  client: MysqlClient; connection: MysqlConnection; database: string; transfer: ReturnType<typeof useMysqlTransfer>;
  close(): void; done(message: string): void;
}) {
  const [confirmation, setConfirmation] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const valid = confirmation === database;
  return <Modal title="Importar archivo .sql" onClose={close} busy={busy}>
    <form onSubmit={async (event) => {
      event.preventDefault();
      if (!valid || busy) return;
      setBusy(true);
      setError('');
      try {
        const count = await transfer.start((id) => client.importSql(connection.id, id, database, confirmation));
        if (count === null) close();
        else done(`${count} sentencias ejecutadas en ${database}.`);
      } catch (failure) {
        setError(errorMessage(failure));
      } finally {
        setBusy(false);
      }
    }}>
      <p className="db-help">Destino {connection.name} · {database}. Kubo ejecuta todas las sentencias del archivo, una a una, con los permisos de esta cuenta: un archivo puede borrar datos o usar otras bases. Importa solo archivos en los que confíes.</p>
      <p className="db-help">Se detiene en el primer error. Lo ya ejecutado permanece.</p>
      <label className="db-confirm-input">Escribe {database} para confirmar
        <input aria-label="Confirmación de importación" value={confirmation} required autoComplete="off" disabled={busy}
          onChange={(event) => setConfirmation(event.target.value)} /></label>
      <MysqlTransferProgress transfer={transfer} />
      {error && <p role="alert" className="db-error">{error}</p>}
      <div className="db-form-actions">
        <button type="button" disabled={busy} onClick={close}>Cancelar</button>
        <button className="db-primary" disabled={!valid || busy}>Seleccionar archivo e importar</button>
      </div>
    </form>
  </Modal>;
}

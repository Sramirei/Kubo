import { useState } from 'react';
import { ChevronDown, ChevronRight, Database, MoreHorizontal, Table2 } from 'lucide-react';
import type { ConnectionInfo, TableInfo } from './types';
import { Action } from './Controls';
import { useContextMenu } from './ContextMenu';
import type { MenuItem } from './ContextMenu';
export type TableAction = 'data' | 'structure' | 'sql' | 'insert' | 'import' | 'export' | 'operations' | 'rename' | 'truncate' | 'drop';
export function tableMenuItems(table: TableInfo, busy: boolean, onAction: (action: TableAction, table: TableInfo) => void): MenuItem[] {
  const ordinary = ['r', 'p'].includes(table.kind);
  return [
    { label: 'Examinar datos', action: () => onAction('data', table), disabled: busy },
    { label: 'Ver estructura', action: () => onAction('structure', table), disabled: busy },
    { label: 'Consulta SELECT', action: () => onAction('sql', table), disabled: busy },
    { label: 'Insertar registro', action: () => onAction('insert', table), disabled: busy || !ordinary },
    { label: 'Importar CSV…', action: () => onAction('import', table), disabled: busy || !ordinary },
    { label: 'Exportar CSV…', action: () => onAction('export', table), disabled: busy },
    { label: 'Operaciones…', action: () => onAction('operations', table), disabled: busy },
    { label: 'Renombrar…', action: () => onAction('rename', table), disabled: busy },
    { label: 'Vaciar tabla…', action: () => onAction('truncate', table), disabled: busy || !ordinary, danger: true },
    { label: `Eliminar ${ordinary ? 'tabla' : 'vista'}…`, action: () => onAction('drop', table), disabled: busy, danger: true },
  ];
}
export function ConnectionTree({ sessions, connection, table, query, busy, onChooseConnection, onRemoveConnection, onChooseTable, onTableAction }: {
  sessions: { info: ConnectionInfo; tables: TableInfo[] }[]; connection: string | null; table: TableInfo | null; query: string; busy: boolean;
  onChooseConnection(id: string): void; onRemoveConnection(id: string): void; onChooseTable(table: TableInfo): void; onTableAction(action: TableAction, table: TableInfo): void;
}) {
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const menu = useContextMenu();
  return <aside className="db-connections"><div className="db-pane-heading"><h2>Conexiones</h2><Database size={17} /></div>
    {!sessions.length && <p className="db-empty">No hay conexiones</p>}
    {sessions.map(session => {
      const tables = session.tables.filter(item => `${item.schema}.${item.name}`.toLocaleLowerCase().includes(query.toLocaleLowerCase().trim()));
      const expanded = !collapsed.has(session.info.id);
      const connectionItems = [{ label: 'Eliminar conexión…', action: () => onRemoveConnection(session.info.id), disabled: busy, danger: true }];
      return <div key={session.info.id} className="db-connection" onContextMenu={event => menu.open(event, `Acciones de la conexión ${session.info.name}`, connectionItems, true)}>
        <div className="db-session-heading"><Action tip={`Abrir ${session.info.database} en ${session.info.host}:${session.info.port}`} disabled={busy} aria-pressed={connection === session.info.id} onClick={() => onChooseConnection(session.info.id)}><Database size={16} /><span>{session.info.name}<small>{session.info.host}:{session.info.port} / {session.info.database}</small></span></Action>
          <Action className="db-menu-trigger" aria-label={`Acciones de la conexión ${session.info.name}`} aria-haspopup="menu" tip="Eliminar esta conexión de Kubo sin borrar la base" disabled={busy} onClick={event => menu.open(event, `Acciones de la conexión ${session.info.name}`, connectionItems)}><MoreHorizontal size={17} /></Action></div>
        {connection === session.info.id && <div className="db-tree"><button className="db-tree-title" aria-expanded={expanded} aria-controls={`db-tree-${session.info.id}`} disabled={busy} onClick={() => setCollapsed(previous => { const next = new Set(previous); if (expanded) next.add(session.info.id); else next.delete(session.info.id); return next; })}>{expanded ? <ChevronDown size={14} /> : <ChevronRight size={14} />}{session.info.database}</button>
          <div id={`db-tree-${session.info.id}`} hidden={!expanded}>{tables.map(item => <div className="db-tree-row" key={JSON.stringify([item.schema, item.name])} onContextMenu={event => menu.open(event, `Acciones de ${item.schema}.${item.name}`, tableMenuItems(item, busy, onTableAction), true)}><Action tip={`Abrir ${item.kind === 'v' || item.kind === 'm' ? 'vista' : 'tabla'} ${item.schema}.${item.name}`} aria-label={`${item.schema}.${item.name}`} aria-pressed={table?.schema === item.schema && table.name === item.name} disabled={busy} onClick={() => onChooseTable(item)}><Table2 size={14} /><span>{item.schema}.{item.name}</span></Action><Action className="db-menu-trigger" tip="Examinar, insertar, exportar u operar sobre esta tabla" aria-label={`Acciones de ${item.schema}.${item.name}`} aria-haspopup="menu" disabled={busy} onClick={event => menu.open(event, `Acciones de ${item.schema}.${item.name}`, tableMenuItems(item, busy, onTableAction))}><MoreHorizontal size={15} /></Action></div>)}
            {!tables.length && !busy && <p className="db-empty">{query.trim() ? 'No hay tablas que coincidan' : 'No hay tablas visibles'}</p>}</div></div>}
      </div>;
    })}{menu.popup}</aside>;
}

import { expect, test } from '@playwright/test';

// Renderer-only fixture. This never connects to a database; native IPC is tested separately.
test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    const records = [{ id: '1', nombre: 'Ana de prueba' }, { id: '2', nombre: 'Luis de prueba' }];
    const columns = [
      { name: 'id', dataType: 'bigint', nullable: false, defaultValue: 'identity', primaryKey: true, generated: true, typeSql: 'pg_catalog.int8' },
      { name: 'nombre', dataType: 'text', nullable: false, defaultValue: null, primaryKey: false, generated: false, typeSql: 'pg_catalog.text' },
    ];
    const constraints: import('../src/features/databases/StructureEditor').ConstraintInfo[] = [];
    const roles = [{name:'fixture_reader',login:false,superuser:false,inherit:true,createDb:false,createRole:false,memberships:[]}];
    const bridge = {
      metadata: { currentWindow: { label: 'main' } },
      transformCallback: () => 1, unregisterCallback: () => {},
      invoke: async (command: string, args: Record<string, unknown>) => {
        if (command.startsWith('plugin:event|')) return 1;
        if (command === 'inspect_environment') return { platform: 'fixture', architecture: 'test', inspectedAt: Date.now(), services: [] };
        if (command === 'db_connect') return { id: 'qa', name: 'Fixture UI', host: '127.0.0.1', port: 5432, database: 'fixture_ui', user: 'test', version: 'fixture' };
        if (command === 'db_profiles') return [];
        if (command === 'db_remember_connection') return [];
        if (command === 'db_save_profile') return [args.profile];
        if (command === 'db_server_catalog') return {databases:[{name:'fixture_ui',owner:'test',connectable:true}],schemas:['public','empty_schema']};
        if (command === 'db_catalog') return [{ schema: 'public', name: 'registros', kind: 'r' }];
        if (command === 'db_structure_catalog') return {columns,indexes:[{name:'registros_pkey',definition:'CREATE UNIQUE INDEX registros_pkey ON public.registros (id)',unique:true,primary:true,valid:true,constraintBacked:true}],constraints,editable:true};
        if (command === 'db_structure_operation') {
          const { action } = args.input as import('../src/features/databases/StructureEditor').StructureInput;
          if (action.kind === 'addConstraint') {
            constraints.push({name:action.constraint.name,kind:'u',definition:'UNIQUE (nombre)',schema:'public',table:'registros',referencedSchema:null,referencedTable:null,validated:true});
          } else if (action.kind === 'dropConstraint') {
            const index=constraints.findIndex(c=>c.name===action.name);if(index>=0)constraints.splice(index,1);
          } else if (action.kind === 'addColumn') {
            const c = action.column;
            columns.push({ name: c.name, dataType: c.dataType.kind, nullable: c.nullable, defaultValue: null, primaryKey: false, generated: false, typeSql: 'pg_catalog.text' });
          } else if ('name' in action) {
            const column = columns.find(c => c.name === action.name);
            if (!column) throw new Error('Unknown fixture column');
            if (action.kind === 'setNullable') column.nullable = action.nullable;
            if (action.kind === 'setColumnType') column.dataType = action.dataType.kind;
            if (action.kind === 'dropColumnDefault') column.defaultValue = null;
            if (action.kind === 'setColumnDefault') column.defaultValue = action.value.kind === 'literal' ? JSON.stringify(action.value.value) : action.value.kind;
          }
          return;
        }
        if (command === 'db_roles') return roles;
        if (command === 'db_programmable_objects') return [{kind:'view',schema:'public',name:'fixture_view',identity:'public.fixture_view',definition:'CREATE OR REPLACE VIEW public.fixture_view AS SELECT 1;'}];
        if (command === 'db_relation_graph') return [];
        if (command === 'db_admin_operation') return;
        if (command === 'db_backup_start') return {id:'fixture-backup',kind:'backup',phase:'completed',bytes:1024,database:'fixture_ui',error:null};
        if (command === 'query_library_read') return {favorites:[],historyEnabled:false,history:[]};
        if (command === 'query_library_change') return {favorites:[],historyEnabled:false,history:[]};
        if (command === 'db_read') return { columns, rows: records.map(record => ({ cells: [{ value: record.id, truncated: false }, { value: record.nombre, truncated: false }], identity: { tableoid: '1', ctid: record.id, xmin: '1' } })), offset: 0, hasMore: false, editable: true };
        if (command === 'db_mutate') {
          const input = args.input as { identity: { ctid: string }; values: { nombre?: string } };
          const record = records.find(record => record.id === input.identity.ctid);
          if (record && input.values.nombre) record.nombre = input.values.nombre;
          return 1;
        }
        if (command === 'db_export_csv') return { cancelled: true, rows: 0, bytes: 0 };
        if (command === 'db_disconnect') return;
        throw new Error(`Unsupported test operation ${command}`);
      },
    };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: bridge });
  });
});
async function openWorkspace(page: import('@playwright/test').Page) {
  await page.goto('/');
  await page.getByRole('navigation').getByRole('button', { name: 'Bases de datos', exact: true }).click();
  await page.getByRole('button', { name: 'Nueva conexión' }).click();
  await page.getByLabel('Usuario', { exact: true }).fill('test');
  await page.getByRole('button', { name: 'Conectar', exact: true }).click();
  await page.getByRole('button', { name: 'public.registros', exact: true }).click();
  await expect(page.getByText('Ana de prueba', { exact: true })).toBeVisible();
}
test('table context menus, collapse, keyboard and explicit record editing', async ({ page }) => {
  await openWorkspace(page);
  const tree = page.getByRole('button', { name: 'fixture_ui', exact: true });
  await tree.click(); await expect(page.getByRole('button', { name: 'public.registros', exact: true })).toBeHidden();
  await expect(page.getByText('Ana de prueba', { exact: true })).toBeVisible();
  await tree.click();
  await page.getByRole('button', { name: 'public.registros', exact: true }).click({ button: 'right' });
  await expect(page.getByRole('menu')).toBeVisible();
  await page.keyboard.press('End'); await expect(page.getByRole('menuitem', { name: 'Eliminar tabla…' })).toBeFocused();
  await page.keyboard.press('Escape'); await expect(page.getByRole('menu')).toHaveCount(0);
  await page.getByRole('radio', { name: 'Seleccionar registro 1' }).check();
  await page.getByRole('button', { name: 'Editar seleccionado' }).click();
  await page.getByLabel('nombre', { exact: true }).fill('Edición comprobada');
  await page.getByRole('button', { name: 'Guardar cambios' }).click();
  await expect(page.getByText('Edición comprobada', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Acciones de tabla', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Exportar CSV…' }).click();
  await page.getByRole('button', { name: 'Guardar CSV…' }).click();
  await expect(page.getByText('Exportación cancelada.', { exact: true })).toBeVisible();
});
for (const width of [720, 1280, 1580]) {
  test(`populated database workspace fits at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 1000 });
    await openWorkspace(page);
    await page.getByRole('button', { name: 'Acciones de tabla', exact: true }).click();
    await expect(page.getByRole('menu')).toBeVisible();
    const bounds = await page.getByRole('menu').boundingBox();
    expect(bounds!.x).toBeGreaterThanOrEqual(0); expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(width);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await page.screenshot({ path: `test-results/database-actions-${width}.png`, fullPage: true });
  });
}

test('schemas, table search, database navigation and checkbox-free inserts', async ({page})=>{
 await openWorkspace(page);
 await page.getByRole('searchbox',{name:'Buscar tablas de la conexión',exact:true}).fill('ausente');
 await expect(page.getByRole('button',{name:'public.registros',exact:true})).toHaveCount(0);
 await expect(page.getByText('Ana de prueba',{exact:true})).toBeVisible();
 await page.getByRole('searchbox',{name:'Buscar tablas de la conexión',exact:true}).clear();
 await page.getByRole('button',{name:'Esquema public',exact:true}).click();
 await expect(page.getByRole('button',{name:'public.registros',exact:true})).toBeHidden();
 await page.getByRole('button',{name:'Esquema public',exact:true}).click();
 await page.getByRole('tab',{name:'Insertar',exact:true}).click();
 await expect(page.getByRole('heading',{name:'Nuevo registro'})).toBeVisible();
 await expect(page.locator('.db-record input[type=checkbox]')).toHaveCount(0);
 await expect(page.getByLabel('Modo de nombre',{exact:true})).toHaveValue('value');
 await page.screenshot({path:'test-results/database-explorer-insert.png',fullPage:true});
 await page.getByRole('button',{name:'Resumen de la base fixture_ui'}).click();
 await page.getByRole('button',{name:'Continuar',exact:true}).click();
 await expect(page.getByRole('heading',{name:'Base de datos fixture_ui'})).toBeVisible();
 await expect(page.getByText('Esquema vacío',{exact:true}).last()).toBeVisible();
 await page.screenshot({path:'test-results/database-explorer-overview.png',fullPage:true});
 await page.getByRole('button',{name:'Acciones de la base fixture_ui'}).click();
 await page.getByRole('menuitem',{name:'Operaciones de base de datos…'}).click();
 await expect(page.getByRole('button',{name:'Eliminar base de datos…'})).toBeVisible();
 await page.getByRole('button',{name:'Eliminar base de datos…'}).click();
 await expect(page.getByRole('button',{name:'Continuar',exact:true})).toBeDisabled();
 await page.getByLabel('Escribe fixture_ui',{exact:true}).fill('fixture_ui');
 await expect(page.getByRole('button',{name:'Continuar',exact:true})).toBeEnabled();
 await page.getByRole('button',{name:'Cancelar',exact:true}).click();
 await page.getByRole('button',{name:'Nueva conexión',exact:true}).click();
 await expect(page.getByRole('combobox',{name:'Motor',exact:true})).toBeEnabled();
 await expect(page.getByRole('combobox',{name:'Motor',exact:true}).getByRole('option',{name:/MySQL/})).toBeEnabled();
});


test('visual structure operations and creation wizard are reachable',async({page})=>{
 await openWorkspace(page);
 await page.getByRole('tab',{name:'Estructura',exact:true}).click();
 await expect(page.getByRole('heading',{name:'Estructura de public.registros'})).toBeVisible();
 await expect(page.getByRole('heading',{name:'registros_pkey · Primario'})).toBeVisible();
 await page.getByLabel('Nombre de columna',{exact:true}).fill('notas');
 await page.getByRole('button',{name:'Añadir columna',exact:true}).click();
 await expect(page.getByRole('button',{name:'Eliminar columna notas…'})).toBeVisible();
 await page.screenshot({path:'test-results/database-visual-structure-fixture.png',fullPage:true});
 await page.getByRole('button',{name:'Nueva tabla',exact:true}).click();
 await expect(page.getByRole('dialog',{name:'Crear tabla o esquema'})).toBeVisible();
 await expect(page.getByRole('button',{name:'Crear esquema',exact:true})).toBeDisabled();
});

// Renderer fixture checks the real confirmation dialog and refresh flow, not PostgreSQL.
test('column nullability requires the exact target and updates the structure', async ({ page }) => {
  await openWorkspace(page);
  await page.getByRole('tab', { name: 'Estructura', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Permitir NULL en id', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'Permitir NULL en nombre', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Confirmar operación' });
  await expect(dialog.getByRole('button', { name: 'Continuar', exact: true })).toBeDisabled();
  await dialog.getByRole('button', { name: 'Cancelar', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Permitir NULL en nombre', exact: true })).toBeEnabled();
  await page.getByRole('button', { name: 'Permitir NULL en nombre', exact: true }).click();
  await dialog.getByLabel('Escribe public.registros.nombre', { exact: true }).fill('public.registros.id');
  await expect(dialog.getByRole('button', { name: 'Continuar', exact: true })).toBeDisabled();
  await dialog.getByLabel('Escribe public.registros.nombre', { exact: true }).fill('public.registros.nombre');
  await dialog.getByRole('button', { name: 'Continuar', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Exigir valor en nombre', exact: true })).toBeEnabled();
  await page.getByRole('button', { name: 'Exigir valor en nombre', exact: true }).click();
  await expect(dialog).toContainText('rechazará el cambio si contienen NULL');
  await dialog.getByLabel('Escribe public.registros.nombre', { exact: true }).fill('public.registros.nombre');
  await dialog.getByRole('button', { name: 'Continuar', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Permitir NULL en nombre', exact: true })).toBeEnabled();
});

test('column type and defaults use explicit confirmation and refresh the renderer', async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 1000 });
  await openWorkspace(page);
  await page.getByRole('tab', { name: 'Estructura', exact: true }).click();
  await page.getByRole('button', { name: 'Editar tipo y default de nombre', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Aplicar tipo', exact: true })).toBeDisabled();
  await page.getByRole('combobox', { name: 'Nuevo tipo', exact: true }).selectOption('varchar');
  await page.getByLabel('Nueva longitud máxima', { exact: true }).fill('100');
  await page.screenshot({ path: 'test-results/column-type-defaults-720.png', fullPage: true });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await page.getByRole('button', { name: 'Aplicar tipo', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Confirmar operación' });
  await expect(dialog).toContainText('varchar(100)');
  await expect(dialog).toContainText('redondear');
  await expect(dialog.getByRole('button', { name: 'Continuar', exact: true })).toBeDisabled();
  await dialog.getByRole('button', { name: 'Cancelar', exact: true }).click();
  await expect(page.getByLabel('Nueva longitud máxima', { exact: true })).toHaveValue('100');
  await page.getByRole('button', { name: 'Aplicar tipo', exact: true }).click();
  await dialog.getByLabel('Escribe public.registros.nombre', { exact: true }).fill('public.registros.nombre');
  await dialog.getByRole('button', { name: 'Continuar', exact: true }).click();
  await expect(page.getByRole('combobox', { name: 'Nuevo tipo', exact: true })).toHaveCount(0);
  await page.getByRole('button', { name: 'Editar tipo y default de nombre', exact: true }).click();
  await expect(page.getByText('Tipo actual: varchar', { exact: true })).toBeVisible();
  await page.getByRole('combobox', { name: 'Nuevo predeterminado', exact: true }).selectOption('literal');
  await page.getByLabel('Valor literal', { exact: true }).fill("O'Reilly");
  await page.getByRole('button', { name: 'Aplicar predeterminado', exact: true }).click();
  await expect(dialog).toContainText("O'Reilly");
  await expect(dialog).toContainText('no modifica filas existentes');
  await dialog.getByLabel('Escribe public.registros.nombre', { exact: true }).fill('public.registros.nombre');
  await dialog.getByRole('button', { name: 'Continuar', exact: true }).click();
  await page.getByRole('button', { name: 'Editar tipo y default de nombre', exact: true }).click();
  await expect(page.getByRole('region', { name: 'Editar columna nombre', exact: true })).toContainText("O'Reilly");
  await page.getByRole('combobox', { name: 'Nuevo predeterminado', exact: true }).selectOption('remove');
  await page.getByRole('button', { name: 'Aplicar predeterminado', exact: true }).click();
  await dialog.getByLabel('Escribe public.registros.nombre', { exact: true }).fill('public.registros.nombre');
  await dialog.getByRole('button', { name: 'Continuar', exact: true }).click();
  await page.getByRole('button', { name: 'Editar tipo y default de nombre', exact: true }).click();
  await expect(page.getByRole('region', { name: 'Editar columna nombre', exact: true })).toContainText('Sin predeterminado');
});

test('constraints, backups and administration are reachable with explicit confirmation',async({page})=>{
  await openWorkspace(page);
  await page.getByRole('tab',{name:'Estructura',exact:true}).click();
  await page.getByRole('button',{name:'Nueva restricción',exact:true}).click();
  await page.getByLabel('Nombre de restricción',{exact:true}).fill('nombre_unique');
  await page.getByRole('group',{name:'Columnas de origen en orden',exact:true}).getByLabel('nombre',{exact:true}).check();
  await page.getByRole('button',{name:'Crear restricción',exact:true}).click();
  const confirm=page.getByRole('dialog',{name:'Confirmar operación',exact:true});
  await expect(confirm.getByRole('button',{name:'Continuar',exact:true})).toBeDisabled();
  await confirm.getByLabel('Escribe public.registros.nombre_unique',{exact:true}).fill('public.registros.nombre_unique');
  await confirm.getByRole('button',{name:'Continuar',exact:true}).click();
  await expect(page.getByRole('button',{name:'Eliminar restricción nombre_unique…',exact:true})).toBeVisible();
  await page.getByRole('tab',{name:'Respaldos',exact:true}).click();
  await page.getByRole('button',{name:'Guardar respaldo…',exact:true}).click();
  await expect(page.getByText('Respaldo guardado · 1024 bytes.',{exact:false})).toBeVisible();
  await page.getByRole('tab',{name:'SQL',exact:true}).click();
  await page.getByRole('textbox',{name:'Consulta SQL',exact:true}).fill("SELECT 'borrador propio';");
  await page.getByRole('tab',{name:'Administración',exact:true}).click();
  await expect(page.getByRole('cell',{name:'fixture_reader',exact:true})).toBeVisible();
  await page.getByRole('button',{name:'Editar public.fixture_view en SQL',exact:true}).click();
  await confirm.getByRole('button',{name:'Continuar',exact:true}).click();
  await expect(page.getByRole('textbox',{name:'Consulta SQL',exact:true})).toHaveValue('CREATE OR REPLACE VIEW public.fixture_view AS SELECT 1;');
});

import { expect, test } from '@playwright/test';

// Renderer-only fixture. This never connects to a database; native IPC is tested separately.
test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    const records = [{ id: '1', nombre: 'Ana de prueba' }, { id: '2', nombre: 'Luis de prueba' }];
    const columns = [
      { name: 'id', dataType: 'bigint', nullable: false, defaultValue: 'identity', primaryKey: true, generated: true, typeSql: 'pg_catalog.int8' },
      { name: 'nombre', dataType: 'text', nullable: false, defaultValue: null, primaryKey: false, generated: false, typeSql: 'pg_catalog.text' },
    ];
    const bridge = {
      metadata: { currentWindow: { label: 'main' } },
      transformCallback: () => 1, unregisterCallback: () => {},
      invoke: async (command: string, args: Record<string, unknown>) => {
        if (command.startsWith('plugin:event|')) return 1;
        if (command === 'inspect_environment') return { platform: 'fixture', architecture: 'test', inspectedAt: Date.now(), services: [] };
        if (command === 'db_connect') return { id: 'qa', name: 'Fixture UI', host: '127.0.0.1', port: 5432, database: 'fixture_ui', user: 'test', version: 'fixture' };
        if (command === 'db_catalog') return [{ schema: 'public', name: 'registros', kind: 'r' }];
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

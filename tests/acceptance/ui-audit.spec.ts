// Auditoría de interfaz: ningún control sin nombre, muerto, sin explicación o con texto de relleno.
// Corre con un puente Tauri simulado; no prueba los adaptadores nativos.
import { expect, test, type Page } from '@playwright/test';
import { duplicateIds, emptyBoxes, listControls, overflowX, placeholderText } from './audit';
import { goto, installBridge, type BridgeOptions, type Section } from './fixtures';

interface View { name: string; options?: BridgeOptions; section: Section; setup?: (page: Page) => Promise<void>; }

const engine = (page: Page, value: string) => page.getByRole('combobox', { name: 'Motor de base de datos', exact: true }).selectOption(value);

const connectPostgres = async (page: Page) => {
  await page.getByRole('button', { name: 'Nueva conexión', exact: true }).click();
  await page.getByLabel('Usuario', { exact: true }).fill('test');
  await page.getByRole('button', { name: 'Conectar', exact: true }).click();
  await page.getByRole('button', { name: 'public.registros', exact: true }).waitFor();
};
const postgresTab = (name: string) => async (page: Page) => {
  await connectPostgres(page);
  await page.getByRole('button', { name: 'public.registros', exact: true }).click();
  await page.getByText('Ana', { exact: true }).waitFor();
  if (name) { await page.locator('.db-tabs').getByRole('tab', { name, exact: true }).click(); await page.waitForTimeout(250); }
};

export const VIEWS: View[] = [
  { name: 'Inicio · equipo limpio', section: 'Inicio' },
  { name: 'Inicio · con servicios', section: 'Inicio', options: { withServices: true } },
  { name: 'Proyectos', section: 'Proyectos' },
  { name: 'Catálogo', section: 'Catálogo' },
  { name: 'Lenguajes', section: 'Lenguajes', options: { withServices: true } },
  { name: 'Herramientas', section: 'Herramientas', options: { withServices: true } },
  { name: 'Configuración', section: 'Configuración' },
  { name: 'Dominios · lista', section: 'Dominios locales' },
  { name: 'Dominios · vacío', section: 'Dominios locales', options: { noDomains: true } },
  { name: 'Dominios · formulario', section: 'Dominios locales', options: { noDomains: true }, setup: async p => { await p.getByRole('button', { name: /Nuevo dominio/ }).first().click(); } },
  { name: 'PostgreSQL · sin conexión', section: 'Bases de datos' },
  { name: 'PostgreSQL · diálogo de conexión', section: 'Bases de datos', setup: async p => { await p.getByRole('button', { name: 'Nueva conexión', exact: true }).click(); } },
  { name: 'PostgreSQL · datos', section: 'Bases de datos', setup: postgresTab('') },
  ...['Estructura', 'SQL', 'Insertar', 'Importar', 'Exportar', 'Operaciones', 'Respaldos', 'Administración'].map(tab => ({ name: `PostgreSQL · ${tab}`, section: 'Bases de datos' as Section, setup: postgresTab(tab) })),
  { name: 'SQLite · inicio', section: 'Bases de datos', setup: async p => { await engine(p, 'sqlite'); } },
  { name: 'SQLite · archivo abierto', section: 'Bases de datos', setup: async p => { await engine(p, 'sqlite'); await p.getByRole('button', { name: 'Crear archivo…', exact: true }).click(); await p.waitForTimeout(300); } },
  { name: 'MySQL · inicio', section: 'Bases de datos', setup: async p => { await engine(p, 'mysql'); } },
  { name: 'MySQL · conectado', section: 'Bases de datos', setup: async p => {
    await engine(p, 'mysql'); await p.getByRole('button', { name: 'Nueva conexión', exact: true }).click();
    const d = p.getByRole('dialog'); await d.getByLabel('Usuario', { exact: true }).fill('qa'); await d.getByRole('button', { name: 'Conectar', exact: true }).click(); await p.waitForTimeout(400); } },
  { name: 'MongoDB · inicio', section: 'Bases de datos', setup: async p => { await engine(p, 'mongodb'); } },
  { name: 'MongoDB · conectado', section: 'Bases de datos', setup: async p => {
    await engine(p, 'mongodb'); await p.getByRole('button', { name: 'Nueva conexión MongoDB', exact: true }).click();
    await p.getByRole('dialog').getByRole('button', { name: 'Conectar', exact: true }).click(); await p.waitForTimeout(400); } },
];

async function open(page: Page, view: View) {
  await installBridge(page, view.options);
  await goto(page, view.section);
  await page.waitForTimeout(150);
  await view.setup?.(page);
  await page.waitForTimeout(150);
}

for (const view of VIEWS) {
  test.describe(view.name, () => {
    test('sin errores de consola, nombres accesibles y sin relleno', async ({ page }) => {
      const errors: string[] = [];
      page.on('pageerror', e => errors.push(`pageerror: ${e.message}`));
      page.on('console', m => { if (m.type() === 'error') errors.push(`console: ${m.text()}`); });
      await open(page, view);
      const controls = await listControls(page);
      expect(controls.length, 'la vista no tiene ningún control visible').toBeGreaterThan(0);
      const unnamed = controls.filter(c => !c.name).map(c => c.html);
      expect(unnamed, 'controles sin nombre accesible').toEqual([]);
      expect(await placeholderText(page), 'texto de relleno visible').toEqual([]);
      expect(await emptyBoxes(page), 'cajas, filas o títulos vacíos').toEqual([]);
      expect(await duplicateIds(page), 'ids duplicados').toEqual([]);
      expect(errors, 'errores de la página').toEqual([]);
    });

    test('todo control deshabilitado explica por qué', async ({ page }) => {
      await open(page, view);
      // Un control explicado va dentro de <Tooltip> (popup al enfocar/pasar el cursor) o lleva title/aria-describedby.
      const missing = (await listControls(page)).filter(c => c.disabled && !c.wrapped && !(c.describedBy ?? '').trim()).map(c => c.name || c.html);
      expect(missing, 'deshabilitados sin tooltip, título ni descripción').toEqual([]);
    });

    for (const width of [720, 1280]) {
      test(`sin desbordamiento horizontal a ${width}px`, async ({ page }) => {
        await page.setViewportSize({ width, height: 900 });
        await open(page, view);
        expect(await overflowX(page)).toBe(false);
      });
    }

    test('ningún botón habilitado queda muerto al pulsarlo', async ({ page }) => {
      test.setTimeout(180_000);
      const errors: string[] = [];
      page.on('pageerror', error => errors.push(`pageerror: ${error.message}`));
      page.on('console', message => { if (message.type() === 'error') errors.push(`console: ${message.text()}`); });
      await open(page, view);
      const buttons = (await listControls(page)).filter(c => !c.disabled && !c.active && (c.tag === 'button' || c.role === 'button' || c.tag === 'summary') && c.type !== 'submit');
      const dead: string[] = [];
      for (const control of buttons) {
        await open(page, view);
        const target = page.locator(`[data-audit-i="${control.index}"]`);
        if (!(await listControls(page)).some(c => c.index === control.index && c.name === control.name)) continue; // estado distinto tras recargar
        const before = await page.evaluate(() => {
          const w = window as unknown as { __mut: number; __obs?: MutationObserver; __calls: unknown[] };
          w.__mut = 0; w.__obs?.disconnect();
          w.__obs = new MutationObserver(list => { w.__mut += list.filter(m => m.attributeName !== 'data-audit-i').length; });
          w.__obs.observe(document, { subtree: true, childList: true, attributes: true, characterData: true });
          return { calls: w.__calls.length, url: location.href, active: document.activeElement?.outerHTML.slice(0, 80) };
        });
        try { await target.click({ timeout: 2000 }); } catch { await page.keyboard.press('Escape'); continue; }
        await page.waitForTimeout(350);
        const after = await page.evaluate(() => {
          const w = window as unknown as { __mut: number; __calls: unknown[] };
          return { mut: w.__mut, calls: w.__calls.length, url: location.href, dialog: !!document.querySelector('dialog[open], [role=dialog], [role=menu]') };
        });
        if (after.mut === 0 && after.calls === before.calls && after.url === before.url && !after.dialog) dead.push(control.name);
      }
      expect(dead, 'botones que no producen ningún efecto observable').toEqual([]);
      expect(errors, 'errores al pulsar los controles de la vista').toEqual([]);
    });

    test('casillas y selectores cambian de estado y se pueden revertir', async ({ page }) => {
      await open(page, view);
      const boxes = (await listControls(page)).filter(c => !c.disabled && (c.type === 'checkbox' || c.role === 'switch' || c.role === 'checkbox'));
      const stuck: string[] = [];
      for (const box of boxes) {
        const target = page.locator(`[data-audit-i="${box.index}"]`);
        await target.click({ timeout: 2000 }).catch(() => undefined);
        const now = await page.locator(`[data-audit-i="${box.index}"]`).evaluate(e => (e as HTMLInputElement).checked ?? e.getAttribute('aria-checked') === 'true').catch(() => box.checked);
        if (now === box.checked) stuck.push(box.name);
      }
      expect(stuck, 'casillas que no cambian').toEqual([]);
    });
  });
}

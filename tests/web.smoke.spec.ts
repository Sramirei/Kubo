import { expect, test } from '@playwright/test';

test('web preview is honest, searchable and navigable', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.goto('/');
  await expect(page).toHaveTitle('Kubo');
  await expect.poll(() => page.locator('.brand img').evaluate((image: HTMLImageElement) => image.complete && image.naturalWidth > 0)).toBe(true);
  expect((await page.request.get('/favicon.ico')).ok()).toBe(true);
  await expect(page.getByRole('heading', { name: 'Inicio', level: 1 })).toBeVisible();
  await expect(page.getByRole('alert')).toContainText('Esta vista web no tiene acceso al sistema');
  await expect(page.getByRole('button', { name: 'Iniciar propios' })).toBeDisabled();
  await page.keyboard.press('Control+k');
  await expect(page.getByRole('searchbox')).toBeFocused();
  await page.getByRole('navigation').getByRole('button', { name: 'Catálogo', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Catálogo', exact: true })).toBeVisible();
  await expect(page.getByText(/La instalación real requiere la aplicación de escritorio/)).toBeVisible();
  await page.getByRole('navigation').getByRole('button', { name: 'Inicio', exact: true }).click();
  await expect(page.getByRole('alert')).toBeVisible();
  for (const section of ['Proyectos']) {
    await page.getByRole('navigation').getByRole('button', { name: section, exact: true }).click();
    await expect(page.getByRole('heading', { name: section, exact: true })).toBeVisible();
    await expect(page.getByRole('alert')).toContainText('Abre Kubo como aplicación de escritorio');
  }
  await page.getByRole('navigation').getByRole('button', { name: 'Dominios locales', exact: true }).click();
  await expect(page.getByRole('heading', {name:'Dominios de Kubo',exact:true})).toBeVisible();
  await expect(page.getByRole('alert')).toContainText('Abre Kubo como aplicación de escritorio');
  await page.getByRole('navigation').getByRole('button', { name: 'Bases de datos', exact: true }).click();
  await expect(page.getByText('No hay conexiones')).toBeVisible();
  await page.getByRole('button', { name: 'Nueva conexión' }).click();
  await page.getByLabel('Usuario', { exact: true }).fill('test');
  await page.getByRole('button', { name: 'Conectar', exact: true }).click();
  await expect(page.getByRole('dialog').getByRole('alert')).toContainText('Abre Kubo como aplicación de escritorio');
  await page.getByRole('button', { name: 'Cerrar', exact: true }).click();
  await page.getByRole('navigation').getByRole('button', { name: 'Configuración' }).click();
  await expect(page.getByText('MIT · Código abierto')).toBeVisible();
  for (const section of ['Lenguajes', 'Herramientas']) {
    await page.getByRole('navigation').getByRole('button', { name: section }).click();
    await expect(page.getByRole('heading', { name: section, exact: true })).toBeVisible();
    await expect(page.getByRole('alert')).toBeVisible();
  }
  expect(errors).toEqual([]);
});

for (const width of [720, 1280]) {
  test(`no horizontal overflow at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 860 });
    await page.goto('/');
    await expect(page.getByRole('alert')).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
    await page.screenshot({ path: `test-results/kubo-${width}.png`, fullPage: true });
  });
}


test('contextual help works with mouse, keyboard and disabled controls', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('alert')).toBeVisible();
  for (const text of ['ESPACIO DE TRABAJO LOCAL', 'Fase 1 · Fundaciones', 'Tu equipo. Tu entorno.', 'Kubo · En desarrollo', 'Hecho para crear, en local.']) {
    await expect(page.getByText(text, { exact: true })).toHaveCount(0);
  }
  const catalog = page.getByRole('navigation').getByRole('button', { name: 'Catálogo', exact: true });
  await catalog.hover();
  await expect(page.getByRole('tooltip')).toContainText('Instala componentes verificados');
  await page.getByRole('tooltip').hover();
  await expect(page.getByRole('tooltip')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('tooltip')).toHaveCount(0);
  await catalog.focus();
  await expect(catalog).toHaveAccessibleDescription(/Instala componentes verificados/);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Catálogo', level: 1 })).toBeVisible();
  await expect(page.getByRole('tooltip')).toHaveCount(0);
  await page.getByRole('navigation').getByRole('button', { name: 'Inicio', exact:true }).click();
  const start = page.getByRole('button', { name: 'Iniciar propios' });
  await start.locator('..').hover();
  await expect(page.getByRole('tooltip')).toContainText('únicamente las instancias registradas');
  await expect(start).toBeDisabled();
  await page.keyboard.press('Escape');
  await page.setViewportSize({ width: 720, height: 860 });
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  await catalog.focus();
  await expect(catalog).toHaveAccessibleName('Catálogo');
  const bounds = await page.getByRole('tooltip').boundingBox();
  expect(bounds).not.toBeNull();
  expect(bounds!.x).toBeGreaterThanOrEqual(0);
  expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(720);
  await page.screenshot({ path: 'test-results/kubo-tooltip-720.png', fullPage: false });
});

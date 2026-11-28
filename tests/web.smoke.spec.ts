import { expect, test } from '@playwright/test';

test('web preview is honest, searchable and navigable', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.goto('/');
  await expect(page).toHaveTitle('Kubo');
  expect(await page.locator('.brand img').evaluate((image: HTMLImageElement) => image.complete && image.naturalWidth > 0)).toBe(true);
  expect((await page.request.get('/favicon.ico')).ok()).toBe(true);
  await expect(page.getByRole('heading', { name: 'Todo listo para crear.' })).toBeVisible();
  await expect(page.getByRole('alert')).toContainText('Esta vista web no tiene acceso al sistema');
  await expect(page.getByRole('button', { name: 'Iniciar todo' })).toBeDisabled();
  await page.keyboard.press('Control+k');
  await expect(page.getByRole('searchbox')).toBeFocused();
  await page.getByRole('button', { name: 'Catálogo', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Catálogo', exact: true })).toBeVisible();
  await expect(page.getByText('Disponible en una próxima fase')).toBeVisible();
  await page.getByRole('button', { name: 'Volver al inicio' }).click();
  await expect(page.getByRole('alert')).toBeVisible();
  for (const section of ['Proyectos', 'Bases de datos', 'Dominios locales']) {
    await page.getByRole('navigation').getByRole('button', { name: section, exact: true }).click();
    await expect(page.getByRole('heading', { name: section, exact: true })).toBeVisible();
    await expect(page.getByText('Disponible en una próxima fase')).toBeVisible();
  }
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

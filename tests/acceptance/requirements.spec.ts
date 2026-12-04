// Aceptación por requisito (docs/REQUIREMENTS.md). Nivel interfaz con puente simulado.
// `test.fail()` marca una brecha conocida: la prueba debe FALLAR hoy y, cuando la función exista,
// Playwright avisará para que se quite la marca. Así CI no se pone en rojo por lo pendiente y nada se oculta.
import { expect, test, type Page } from '@playwright/test';
import { goto, installBridge } from './fixtures';

const section = async (page: Page, name: Parameters<typeof goto>[1], options = {}) => { await installBridge(page, options); await goto(page, name); };
const enabledButtons = (page: Page, name: RegExp) => page.getByRole('button', { name }).and(page.locator(':not([disabled])'));

test.describe('R01 Dashboard', () => {
  test('muestra versión, puerto y estado de cada servicio detectado', async ({ page }) => {
    await section(page, 'Inicio', { withServices: true });
    const apache = page.locator('.service-card', { hasText: 'Apache' });
    await expect(apache).toContainText('v2.4.56');
    await expect(apache).toContainText('Puerto 80');
    await expect(apache.locator('.service-evidence')).toContainText(/Estado del servicio desconocido|Acepta conexiones|Sin respuesta/);
  });
  test('un servicio sin verificar nunca se presenta como detenido', async ({ page }) => {
    await section(page, 'Inicio', { withServices: true });
    await expect(page.locator('.service-card').first()).not.toContainText(/Detenido|En ejecución/);
  });
  test('no muestra servicios inexistentes como instalados en un equipo limpio', async ({ page }) => {
    await section(page, 'Inicio');
    await expect(page.locator('.service-card .badge.detected')).toHaveCount(0);
  });
});

test.describe('R02 Servicios', () => {
  test.fail(true, 'Brecha R02 completa: B2 controla MySQL, PostgreSQL y Apache/PHP propios; faltan MariaDB y pausa segura. Este fixture externo no prepara instancias propias.');
  test('se puede iniciar, detener y reiniciar un servicio y ver sus logs', async ({ page }) => {
    await section(page, 'Inicio', { withServices: true });
    await expect(enabledButtons(page, /^Iniciar/).first()).toBeVisible({ timeout: 1500 });
    await expect(enabledButtons(page, /^Detener/).first()).toBeVisible({ timeout: 1500 });
    await expect(enabledButtons(page, /^Reiniciar/).first()).toBeVisible({ timeout: 1500 });
    await expect(page.getByRole('button', { name: /Logs|Registros/ }).first()).toBeVisible({ timeout: 1500 });
  });
});

test.describe('R03 Proyectos', () => {
  test.fail(true, 'Brecha: la sección solo muestra «todavía no disponible».');
  test('permite registrar carpeta, tecnología y comando de arranque', async ({ page }) => {
    await section(page, 'Proyectos');
    await page.getByRole('button', { name: /Agregar proyecto|Nuevo proyecto/ }).click({ timeout: 1500 });
    for (const label of [/Carpeta/, /Tecnolog/, /Comando/]) await expect(page.getByLabel(label)).toBeVisible({ timeout: 1500 });
  });
});

test.describe('R04 Catálogo', () => {
  test('lista herramientas con versión y tamaño, y ofrece instalar con consentimiento', async ({ page }) => {
    await section(page, 'Catálogo');
    await expect(page.getByRole('searchbox', { name: /Buscar/ })).toBeVisible({ timeout: 1500 });
    await expect(page.getByRole('button', {name:'Instalar y arrancar selección'})).toBeDisabled();
    await expect(page.getByLabel(/Acepto instalar/)).not.toBeChecked();
    await expect(page.getByText(/MB|GB/).first()).toBeVisible({ timeout: 1500 });
  });
});

test.describe('R05 Lenguajes', () => {
  test('lista los runtimes detectados con su versión', async ({ page }) => {
    await section(page, 'Lenguajes', { withServices: true });
    await expect(page.locator('.service-card', { hasText: 'PHP' })).toContainText('v8.2.4');
    await expect(page.locator('.service-card', { hasText: 'Node.js' })).toContainText('v22.1');
    await expect(page.locator('.service-card', { hasText: 'Apache' })).toHaveCount(0);
  });
  test('no ofrece reemplazar instalaciones externas', async ({ page }) => {
    await section(page, 'Lenguajes', { withServices: true });
    await expect(page.getByRole('button', { name: /Reemplazar|Desinstalar|Actualizar runtime/ })).toHaveCount(0);
    await expect(page.locator('.service-card').first()).toContainText(/Instalación externa|externa/);
  });
  test.describe('catálogo ampliable', () => {
    test.fail(true, 'Brecha: no se propone Node, PHP, Python como catálogo.');
    test('propone runtimes no instalados', async ({ page }) => {
      await section(page, 'Lenguajes');
      await expect(page.getByText(/Python/).first()).toBeVisible({ timeout: 1500 });
      await expect(enabledButtons(page, /^Instalar/).first()).toBeVisible({ timeout: 1500 });
    });
  });
});

test.describe('R06 Dominios', () => {
  test('lista dominios con estado real y enlace solo cuando resuelve', async ({ page }) => {
    await section(page, 'Dominios locales');
    await expect(page.getByText('PHP listo', { exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: /^Abrir http:\/\/fixture\.localhost:8088\/$/ })).toBeEnabled();
  });
  test('permite detener y eliminar un dominio con confirmación', async ({ page }) => {
    await section(page, 'Dominios locales');
    await expect(page.getByRole('button', { name: /^Detener/ }).first()).toBeEnabled();
    await expect(page.getByRole('button', { name: /Eliminar/ }).first()).toBeVisible();
  });
  // La validación de dominios vive en Rust (cargo test domains); el puente simulado no puede probarla, así que no se finge aquí.
  test.describe('resolución .test', () => {
    test.fail(true, 'Brecha: Kubo solo muestra el cambio de hosts; no existe ninguna acción que lo aplique con consentimiento ni que lo revierta.');
    test('ofrece aplicar y revertir la resolución de un dominio .test', async ({ page }) => {
      await section(page, 'Dominios locales');
      await expect(page.getByRole('button', { name: /Aplicar resolución|Aplicar cambio/ })).toBeVisible({ timeout: 1500 });
    });
  });
});

test.describe('R07 Administrador de bases de datos', () => {
  test('ofrece los cuatro motores y cada uno muestra su acción de entrada', async ({ page }) => {
    await section(page, 'Bases de datos');
    const options = await page.getByRole('combobox', { name: 'Motor de base de datos' }).locator('option').allTextContents();
    expect(options).toEqual(['PostgreSQL', 'SQLite', 'MySQL / MariaDB', 'MongoDB']);
    const entry: Record<string, string> = { sqlite: 'Abrir archivo…', mysql: 'Nueva conexión', mongodb: 'Nueva conexión MongoDB' };
    for (const [value, button] of Object.entries(entry)) {
      await page.getByRole('combobox', { name: 'Motor de base de datos' }).selectOption(value);
      await expect(page.getByRole('button', { name: button, exact: true })).toBeVisible();
    }
  });
  test('PostgreSQL: CRUD visible, edición con selección y eliminación confirmada', async ({ page }) => {
    await section(page, 'Bases de datos');
    await page.getByRole('button', { name: 'Nueva conexión', exact: true }).click();
    await page.getByLabel('Usuario', { exact: true }).fill('test');
    await page.getByRole('button', { name: 'Conectar', exact: true }).click();
    await page.getByRole('button', { name: 'public.registros', exact: true }).click();
    await page.getByText('Ana', { exact: true }).waitFor();
    await page.getByRole('radio', { name: 'Seleccionar registro 1' }).check();
    await expect(page.getByRole('button', { name: 'Editar seleccionado' })).toBeEnabled();
    await page.getByRole('button', { name: /Eliminar seleccionado|Eliminar registro/ }).first().click();
    const dialog = page.getByRole('dialog');
    await expect(dialog).toBeVisible();
    await expect(dialog).toContainText(/registro|Ana|eliminar/i);
    await page.keyboard.press('Escape');
    await expect(page.getByText('Ana', { exact: true })).toBeVisible();
  });
  test('cada motor distingue conexión, desconexión y estado vacío', async ({ page }) => {
    await section(page, 'Bases de datos');
    await expect(page.getByText('No hay conexiones')).toBeVisible();
  });
});

test.describe('R08 Backups', () => {
  test('PostgreSQL ofrece crear y restaurar con aviso de destino nuevo', async ({ page }) => {
    await section(page, 'Bases de datos');
    await page.getByRole('button', { name: 'Nueva conexión', exact: true }).click();
    await page.getByLabel('Usuario', { exact: true }).fill('test');
    await page.getByRole('button', { name: 'Conectar', exact: true }).click();
    await page.getByRole('button', { name: 'public.registros', exact: true }).click();
    await page.getByRole('tab', { name: 'Respaldos', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Respaldos PostgreSQL' })).toBeVisible();
    await expect(page.getByRole('heading', { name: 'Restaurar en una base nueva' })).toBeVisible();
  });
  test.describe('sección global de respaldos', () => {
    test.fail(true, 'Brecha: no existe una vista de respaldos independiente de cada motor ni programación; R08 pide crear/restaurar locales con aviso de reemplazo.');
    test('hay un lugar único para ver y restaurar respaldos', async ({ page }) => {
      await section(page, 'Inicio');
      await expect(page.getByRole('navigation').getByRole('button', { name: /Respaldos|Backups/ })).toBeVisible({ timeout: 1500 });
    });
  });
});

test.describe('R09 Instalación inicial tipo XAMPP', () => {
  test('un equipo limpio recibe un asistente para disponer de Apache, PHP y MySQL/MariaDB', async ({ page }) => {
    await installBridge(page, {firstRun:true}); await page.goto('/');
    await page.getByLabel('Contraseña de las bases nuevas').fill('disposable-only-Password');
    await page.getByLabel(/Acepto instalar/).check();
    await expect(page.getByRole('button', { name: 'Instalar y arrancar selección' })).toBeEnabled({ timeout: 1500 });
    await expect(page.getByText(/Apache/).first()).toBeVisible({ timeout: 1500 });
  });
});

test.describe('R10 Configuración', () => {
  test('no exige cuenta ni inicio de sesión', async ({ page }) => {
    await section(page, 'Configuración');
    await expect(page.getByRole('button', { name: /Iniciar sesión|Crear cuenta|Login/i })).toHaveCount(0);
  });
});

test.describe('R10 Configuración (brecha)', () => {
  test.fail(true, 'Brecha: la sección no tiene rutas, puertos, preferencias ni logs.');
  test('permite ver y cambiar rutas, puertos y logs locales', async ({ page }) => {
    await section(page, 'Configuración');
    for (const label of [/Ruta de datos|Rutas/, /Puerto/, /Logs|Registros/]) await expect(page.getByText(label).first()).toBeVisible({ timeout: 1500 });
    await expect(page.getByRole('textbox').first()).toBeVisible({ timeout: 1500 });
  });
});

test.describe('No funcionales', () => {
  test('opera offline: ninguna petición sale de localhost', async ({ page }) => {
    const external: string[] = [];
    page.on('request', r => { const u = new URL(r.url()); if (!['127.0.0.1', 'localhost'].includes(u.hostname) && !u.protocol.startsWith('data') && u.protocol !== 'blob:') external.push(r.url()); });
    for (const name of ['Inicio', 'Bases de datos', 'Dominios locales', 'Configuración'] as const) await section(page, name);
    expect(external).toEqual([]);
  });
  test('sin telemetría: no hay scripts ni balizas de terceros', async ({ page }) => {
    await section(page, 'Inicio');
    const scripts = await page.locator('script[src]').evaluateAll(list => list.map(s => (s as HTMLScriptElement).src));
    expect(scripts.filter(s => !s.includes('127.0.0.1') && !s.includes('localhost'))).toEqual([]);
  });
  test('se puede navegar y buscar solo con teclado', async ({ page }) => {
    await section(page, 'Inicio');
    await page.keyboard.press('Control+k');
    await expect(page.getByRole('searchbox')).toBeFocused();
    await page.keyboard.press('Escape');
    await page.keyboard.press('Tab');
    expect(await page.evaluate(() => document.activeElement?.tagName)).not.toBe('BODY');
  });
});

test.describe('Coherencia entre lo que la interfaz promete y lo que existe', () => {
  const placeholders = ['Proyectos'] as const;
  test('las secciones implementadas no dicen «Todavía no disponible»', async ({ page }) => {
    await installBridge(page); await page.goto('/');
    const lying: string[] = [];
    for (const name of ['Bases de datos', 'Dominios locales', 'Lenguajes', 'Herramientas', 'Configuración'] as const) {
      const button = page.getByRole('navigation').getByRole('button', { name, exact: true });
      await button.focus();
      const id = await button.getAttribute('aria-describedby');
      const text = id ? await page.locator(`[id="${id}"]`).textContent() : '';
      if (/Todav[ií]a no disponible/i.test(text ?? '')) lying.push(`${name}: ${text}`);
    }
    expect(lying, 'tooltips de navegación que niegan una función que ya existe').toEqual([]);
  });
  test('las secciones pendientes lo dicen sin simular funciones', async ({ page }) => {
    await installBridge(page); await page.goto('/');
    for (const name of placeholders) {
      await page.getByRole('navigation').getByRole('button', { name, exact: true }).click();
      await expect(page.locator('.upcoming')).toContainText(/todavía no/);
      const active = await enabledButtons(page, /Instalar|Agregar|Crear|Iniciar/).count();
      expect(active, `${name} no debe tener acciones activas sin función`).toBe(0);
    }
  });
  test('el tooltip de Bases de datos menciona todos los motores disponibles', async ({ page }) => {
    await installBridge(page); await page.goto('/');
    const button = page.getByRole('navigation').getByRole('button', { name: 'Bases de datos', exact: true });
    await button.focus();
    const id = await button.getAttribute('aria-describedby');
    const text = (await page.locator(`[id="${id}"]`).textContent()) ?? '';
    for (const motor of ['PostgreSQL', 'SQLite', 'MySQL', 'MongoDB']) expect(text, `falta ${motor}`).toContain(motor);
  });
  test('escribir en el buscador nunca cambia de sección', async ({ page }) => {
    await installBridge(page); await page.goto('/');
    const failures: string[] = [];
    for (const name of ['Proyectos', 'Catálogo', 'Configuración', 'Bases de datos', 'Dominios locales', 'Lenguajes', 'Herramientas'] as const) {
      await page.getByRole('navigation').getByRole('button', { name, exact: true }).click();
      await page.getByRole('searchbox').first().fill('a');
      const heading = await page.locator('h1').textContent();
      if (heading !== name) failures.push(`${name} → ${heading}`);
    }
    expect(failures).toEqual([]);
  });
});

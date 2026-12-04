import {expect,test} from '@playwright/test';
import {installBridge} from './acceptance/fixtures';
test('owned service UI prepares, starts, confirms restart, logs and opens connection without exposing password',async({page})=>{
 await installBridge(page,{withServices:true,ownedInstances:true});await page.goto('/');
 await page.getByRole('button',{name:'Preparar instancia',exact:true}).click();
 await page.getByLabel('Nombre de instancia').fill('PG propia');await page.getByLabel('Puerto de instancia').fill('55439');await page.getByLabel('Contraseña inicial').fill('temporary-fixture');
 await page.getByRole('button',{name:'Crear instancia propia'}).click();await expect(page.getByRole('dialog')).toHaveCount(0);
 await page.getByRole('button',{name:'Iniciar PG propia',exact:true}).click();await expect(page.getByText('Activo · Salud comprobada al arrancar')).toBeVisible();
 await page.getByRole('button',{name:'Reiniciar PG propia',exact:true}).click();await expect(page.getByRole('dialog')).toContainText('transacciones abiertas');
 let actions=await page.evaluate(()=>(window as unknown as {__calls:{command:string}[]}).__calls.filter(c=>c.command==='service_action').length);expect(actions).toBe(1);
 await page.getByRole('button',{name:'Confirmar reinicio'}).click();await expect(page.getByRole('dialog')).toHaveCount(0);
 await page.getByRole('button',{name:'Logs de PG propia'}).click();await expect(page.getByRole('dialog')).toContainText('Fixture: registro de instancia propia');await page.getByRole('button',{name:'Cerrar',exact:true}).click();
 await page.getByRole('button',{name:'Conectar',exact:true}).click();const dialog=page.getByRole('dialog');await expect(dialog).toContainText('Nueva conexión');await expect(dialog.getByLabel('Host',{exact:true})).toHaveValue('127.0.0.1');await expect(dialog.getByLabel('Puerto',{exact:true})).toHaveValue('55439');await expect(dialog.getByLabel('Usuario',{exact:true})).toHaveValue('fixture_user');await expect(dialog.getByLabel('Contraseña',{exact:true})).toBeEmpty();
 const body=await page.locator('body').innerText();expect(body).not.toContain('temporary-fixture');
 actions=await page.evaluate(()=>(window as unknown as {__calls:{command:string}[]}).__calls.filter(c=>c.command==='db_connect').length);expect(actions).toBe(0);
});
test('owned services panel fits narrow layout and keeps external detection read only',async({page})=>{
 await installBridge(page,{withServices:true,ownedInstances:true});await page.setViewportSize({width:720,height:860});await page.goto('/');
 await expect(page.getByRole('heading',{name:'Instancias propias de Kubo'})).toBeVisible();await expect(page.getByRole('button',{name:'Iniciar propios'})).toBeDisabled();
 await expect(page.locator('.service-card').first()).toContainText('Kubo no controla este proceso');
 expect(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth)).toBe(true);
 await page.screenshot({path:'test-results/kubo-owned-services-720.png',fullPage:true});
});

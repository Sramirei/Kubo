import {expect,test} from '@playwright/test';
import {installBridge} from './acceptance/fixtures';
// Renderer fixture only; Rust/native acceptance exercises the actual MCP and database boundaries.
test('opens a proposed SQL draft from another engine and preserves the main PostgreSQL draft',async({page})=>{
 await installBridge(page,{agentProposal:true});await page.goto('/');
 const navigation=page.getByRole('navigation');await navigation.getByRole('button',{name:'Bases de datos',exact:true}).click();
 await page.getByRole('button',{name:'Nueva conexión',exact:true}).click();const dialog=page.getByRole('dialog',{name:'Nueva conexión',exact:true});await dialog.getByLabel('Usuario',{exact:true}).fill('qa');await dialog.getByRole('button',{name:'Conectar',exact:true}).click();
 await page.getByRole('tab',{name:'SQL',exact:true}).click();await page.getByLabel('Consulta SQL',{exact:true}).fill('SELECT original_draft');
 await page.getByLabel('Motor de base de datos',{exact:true}).selectOption('sqlite');await navigation.getByRole('button',{name:'Configuración',exact:true}).click();
 await page.getByText('Propuesta fixture · Codex',{exact:true}).click();await page.getByRole('button',{name:'Abrir Propuesta fixture en editor',exact:true}).click();
 await expect(page.getByLabel('Motor de base de datos',{exact:true})).toHaveValue('postgres');
 await expect(page.getByRole('region',{name:'Borrador de agente Propuesta fixture'}).getByLabel('Consulta SQL',{exact:true})).toHaveValue('SELECT proposed_draft');
 const sql=page.getByLabel('Consulta SQL',{exact:true});await expect(sql).toHaveCount(2);await expect(sql.nth(1)).toHaveValue('SELECT original_draft');
 const calls=await page.evaluate(()=>(window as unknown as {__calls:{command:string}[]}).__calls);expect(calls.some(c=>c.command==='db_execute')).toBe(false);
 await page.screenshot({path:'test-results/mcp-proposal.png',fullPage:true});
});

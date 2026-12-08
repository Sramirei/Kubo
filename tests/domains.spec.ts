import {expect,test} from '@playwright/test';
// Renderer fixtures only; Apache execution is verified with disposable native projects.
test.beforeEach(async({page})=>{
 await page.addInitScript(()=>{
  let domains=[{config:{domain:'fixture.localhost',projectPath:'/fixture/php-app',documentRoot:'/fixture/php-app/public',port:8088,providerId:'fixture'},state:'php_ready',url:'http://fixture.localhost:8088/',resolution:'browser_localhost',error:null}];
  Object.assign(window,{isTauri:true,__TAURI_INTERNALS__:{metadata:{currentWindow:{label:'main'}},transformCallback:()=>1,unregisterCallback:()=>{},invoke:async(command:string,args:{domain?:string;input?:{domain:string;projectPath:string;port:number;providerId:string}}={})=>{
   if(command.startsWith('plugin:event|'))return 1;
   if(command==='inspect_environment')return {platform:'fixture',architecture:'test',inspectedAt:Date.now(),services:[]};
   if(command==='db_profiles')return [];
   if(command==='installer_snapshot')return {needsSetup:false,destination:'/fixture',packages:[],job:null,unavailable:null};
   if(command==='domain_list')return domains;
   if(command==='domain_providers')return [{id:'fixture',label:'Apache/PHP de prueba',apachePath:'/fixture/httpd',available:true,reason:null}];
   if(command==='domain_detect')return {domains:location.search.includes('discovery')?[{domain:'externa.test',sources:['apache'],originFiles:['/fixture/apache/sites.conf'],documentRoot:'/fixture/external/public',port:80,address:null,managed:domains.some(d=>d.config.domain==='externa.test'),kuboHostsLine:false,importable:true,importName:'externa.test',note:null}]:[],scanned:[],warnings:[]};
   if(command==='domain_create'&&args.input){const config={...args.input,documentRoot:args.input.projectPath};const created={config,state:'stopped',url:`http://${config.domain}:${config.port}/`,resolution:'hosts_entry_present',error:null};domains.push(created);return created;}
   if(command==='domain_update'&&args.input){const input=args.input;domains=domains.map(d=>d.config.domain===args.domain?{...d,config:{...input,documentRoot:input.projectPath},url:`http://${input.domain}:${input.port}/`}:d);return domains.find(d=>d.config.domain===args.domain);}
   if(command==='domain_open')return;
   if(command==='project_list')return [{id:'p1',name:'Tienda Vite',path:'/fixture/tienda',technology:'Node',startCommand:'',notes:'',technologies:['Node'],available:true}];
   if(command==='project_runtime_status')return {projectId:'p1',state:'stopped',url:null,error:null,recipe:null};
   throw new Error(`Unsupported test operation: ${command}`);
  }}});
 });
});
test('detected site can be reviewed, imported and edited without changing its source',async({page})=>{
 await page.goto('/?discovery=1');
 await page.getByRole('navigation').getByRole('button',{name:'Dominios locales',exact:true}).click();
 await expect(page.getByRole('heading',{name:'externa.test',exact:true})).toBeVisible();
 await page.getByRole('button',{name:'Ver origen de externa.test'}).click();
 await expect(page.getByText('/fixture/apache/sites.conf',{exact:true})).toBeVisible();
 await page.getByRole('button',{name:'Cerrar',exact:true}).click();
 await page.getByRole('button',{name:'Importar externa.test a Kubo'}).click();
 await expect(page.getByLabel('Dominio',{exact:true})).toHaveValue('externa.test');
 await expect(page.getByPlaceholder('/ruta/al/proyecto')).toHaveValue('/fixture/external/public');
 await expect(page.getByLabel('Puerto',{exact:true})).toHaveValue('8089');
 await page.getByRole('button',{name:'Guardar dominio',exact:true}).click();
 await expect(page.getByRole('button',{name:'Importar externa.test a Kubo'})).toHaveCount(0);
 await page.getByRole('button',{name:'Editar externa.test',exact:true}).click();
 await page.getByLabel('Puerto',{exact:true}).fill('8099');
 await page.getByRole('button',{name:'Guardar cambios',exact:true}).click();
 await expect(page.getByRole('dialog')).toHaveCount(0);
 await expect(page.getByText('HTTP · 8099',{exact:true})).toBeVisible();
 await expect(page.getByRole('alert')).toHaveCount(0);
});
for(const width of [720,1280]){
 test(`domains remain searchable and fit at ${width}px`,async({page})=>{
  await page.setViewportSize({width,height:900});await page.goto('/');
  await page.getByRole('navigation').getByRole('button',{name:'Dominios locales',exact:true}).click();
  await expect(page.getByText('PHP listo',{exact:true})).toBeVisible();
  await expect(page.getByRole('button',{name:'Abrir http://fixture.localhost:8088/'})).toBeEnabled();
  await page.getByRole('searchbox',{name:'Buscar dominios',exact:true}).fill('no-existe');
  await expect(page.getByRole('heading',{name:'Dominios locales',exact:true})).toBeVisible();
  await expect(page.getByText('No hay dominios que coincidan con la búsqueda.')).toBeVisible();
  await page.getByRole('searchbox',{name:'Buscar dominios',exact:true}).clear();
  expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBe(true);
  await page.screenshot({path:`test-results/domains-browser-fixture-${width}.png`,fullPage:true});
 });
}
for(const width of [380,720,1280]){
 test(`static and proxy forms fit and keep their type at ${width}px`,async({page})=>{
  await page.setViewportSize({width,height:900});await page.goto('/');
  await page.getByRole('navigation').getByRole('button',{name:'Dominios locales',exact:true}).click();
  await page.getByRole('button',{name:'Nuevo dominio',exact:true}).click();
  const dialog=page.getByRole('dialog');
  const fits=()=>dialog.evaluate(node=>node.scrollWidth<=node.clientWidth);
  await page.getByLabel('Dominio',{exact:true}).fill('tienda.localhost');
  await page.getByLabel('Tipo de sitio').selectOption('proxy');
  await page.getByLabel('Proyecto registrado').selectOption('p1');
  await expect(dialog.getByText(/activa «Publicar con un dominio de Kubo»/)).toBeVisible();
  expect(await fits()).toBe(true);
  await page.screenshot({path:`test-results/domains-proxy-form-${width}.png`});
  await page.getByLabel('Tipo de sitio').selectOption('static');
  await page.getByLabel('Carpeta compilada').fill('/fixture/web/dist');
  await page.getByLabel('Es una SPA: servir index.html en rutas desconocidas').check();
  expect(await fits()).toBe(true);
  await page.screenshot({path:`test-results/domains-static-form-${width}.png`});
  await page.getByRole('button',{name:'Guardar dominio',exact:true}).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText('SPA',{exact:true})).toBeVisible();
  await page.getByRole('button',{name:'Editar tienda.localhost',exact:true}).click();
  await expect(page.getByLabel('Tipo de sitio')).toHaveValue('static');
  await expect(page.getByRole('alert')).toHaveCount(0);
 });
}

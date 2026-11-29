import {expect,test} from '@playwright/test';
// Renderer fixtures only; Apache execution is verified with disposable native projects.
test.beforeEach(async({page})=>{
 await page.addInitScript(()=>{
  Object.assign(window,{isTauri:true,__TAURI_INTERNALS__:{metadata:{currentWindow:{label:'main'}},transformCallback:()=>1,unregisterCallback:()=>{},invoke:async(command:string)=>{
   if(command.startsWith('plugin:event|'))return 1;
   if(command==='inspect_environment')return {platform:'fixture',architecture:'test',inspectedAt:Date.now(),services:[]};
   if(command==='db_profiles')return [];
   if(command==='domain_list')return [{config:{domain:'fixture.localhost',projectPath:'/fixture/php-app',documentRoot:'/fixture/php-app/public',port:8088,providerId:'fixture'},state:'php_ready',url:'http://fixture.localhost:8088/',resolution:'browser_localhost',error:null}];
   if(command==='domain_providers')return [{id:'fixture',label:'Apache/PHP de prueba',apachePath:'/fixture/httpd',available:true,reason:null}];
   if(command==='domain_open')return;
   throw new Error(`Unsupported test operation: ${command}`);
  }}});
 });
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

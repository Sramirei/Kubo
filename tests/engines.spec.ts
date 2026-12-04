import {expect,test} from '@playwright/test';
// Renderer fixtures only. Real adapters are verified independently with temporary databases.
test.beforeEach(async({page})=>{
  await page.addInitScript(()=>{
    const bridge={metadata:{currentWindow:{label:'main'}},transformCallback:()=>1,unregisterCallback:()=>{},invoke:async(command:string,args:Record<string,unknown>={})=>{
      if(command.startsWith('plugin:event|'))return 1;
      if(command==='inspect_environment')return {platform:'renderer fixture',architecture:'test',inspectedAt:Date.now(),services:[]};
      if(['db_profiles','sqlite_profiles','mysql_profiles','mongo_profiles'].includes(command))return [];
      if(command==='query_library_read')return {favorites:[],historyEnabled:false,history:[]};
      if(command==='sqlite_create')return {id:'sqlite-fixture',name:'fixture.sqlite',path:'/renderer-fixture/fixture.sqlite',readOnly:false};
      if(command==='sqlite_catalog')return [];
      if(command==='mysql_connect'){const input=args.input as Record<string,unknown>;return {...input,password:undefined,id:'mysql-fixture',database:'mysql_fixture',product:'MariaDB',version:'renderer fixture'};}
      if(command==='mysql_catalog')return [{name:'mysql_fixture',tables:[]}];
      if(command==='mongo_connect')return {id:'mongo-fixture',host:'127.0.0.1',port:27017,username:null,authDatabase:'admin'};
      if(command==='mongo_catalog')return {databases:[],collections:[]};
      throw new Error(`Unsupported renderer fixture command: ${command}`);
    }};
    Object.assign(window,{isTauri:true,__TAURI_INTERNALS__:bridge});
  });
});
test('engine switching preserves SQLite and MySQL drafts and keeps MongoDB documental',async({page})=>{
  await page.goto('/');
  await page.getByRole('navigation').getByRole('button',{name:'Bases de datos',exact:true}).click();
  const motor=page.getByRole('combobox',{name:'Motor de base de datos',exact:true});
  await motor.selectOption('sqlite');
  await page.getByRole('button',{name:'Crear archivo…',exact:true}).click();
  await page.getByRole('tab',{name:'SQL',exact:true}).click();
  await page.getByRole('textbox',{name:'Editor SQL SQLite',exact:true}).fill("SELECT 'SQLite conservado';");
  await motor.selectOption('mysql');
  await page.getByRole('button',{name:'Nueva conexión',exact:true}).click();
  const dialog=page.getByRole('dialog',{name:'Nueva conexión MySQL / MariaDB',exact:true});
  await dialog.getByLabel('Usuario',{exact:true}).fill('fixture');
  await dialog.getByRole('button',{name:'Conectar',exact:true}).click();
  await page.getByRole('button',{name:'SQL',exact:true}).click();
  await page.getByRole('textbox',{name:'Consulta SQL',exact:true}).fill("SELECT 'MySQL conservado';");
  await motor.selectOption('mongodb');
  await expect(page.getByRole('heading',{name:'No hay conexiones MongoDB',exact:true})).toBeVisible();
  await expect(page.getByRole('textbox',{name:'Consulta SQL',exact:true})).toHaveCount(0);
  await page.getByRole('button',{name:'Nueva conexión MongoDB',exact:true}).click();
  await page.getByRole('dialog',{name:'Conectar a MongoDB',exact:true}).getByRole('button',{name:'Conectar',exact:true}).click();
  await expect(page.getByRole('heading',{name:'Explorar MongoDB',exact:true})).toBeVisible();
  await motor.selectOption('sqlite');
  await expect(page.getByRole('textbox',{name:'Editor SQL SQLite',exact:true})).toHaveValue("SELECT 'SQLite conservado';");
  await motor.selectOption('mysql');
  await expect(page.getByRole('textbox',{name:'Consulta SQL',exact:true})).toHaveValue("SELECT 'MySQL conservado';");
});
for(const width of [720,1280])test(`all engine entry screens fit at ${width}px`,async({page})=>{
  await page.setViewportSize({width,height:1000});await page.goto('/');
  await page.getByRole('navigation').getByRole('button',{name:'Bases de datos',exact:true}).click();
  for(const engine of ['postgres','sqlite','mysql','mongodb']){
    await page.getByRole('combobox',{name:'Motor de base de datos',exact:true}).selectOption(engine);
    if(engine==='sqlite')await expect(page.getByRole('button',{name:'Abrir archivo…',exact:true})).toBeVisible();
    if(engine==='mysql')await expect(page.getByRole('button',{name:'Nueva conexión',exact:true})).toBeVisible();
    if(engine==='mongodb')await expect(page.getByRole('button',{name:'Nueva conexión MongoDB',exact:true})).toBeVisible();
    expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBe(true);
    await page.screenshot({path:`test-results/engine-${engine}-${width}.png`,fullPage:true});
  }
});

// Executed only by contributors/CI; final users receive prebuilt verified archives.
import {createWriteStream} from 'node:fs';
import {access,copyFile,mkdir,readFile,rm,writeFile} from 'node:fs/promises';
import {pipeline} from 'node:stream/promises';import {Readable} from 'node:stream';
import {basename,join,resolve} from 'node:path';import {fileURLToPath} from 'node:url';
import {digest,run,relocate} from './linux-package.mjs';
if(process.platform!=='linux'||process.arch!=='x64')throw new Error('The Linux stack targets glibc x86_64 only.');
const repo=resolve(fileURLToPath(new URL('..',import.meta.url))),root=join(repo,'.kubo-build/stack/linux-x86_64'),out=join(repo,'src-tauri/resources/stack/linux-x86_64'),web=join(root,'web'),deps=join(root,'deps');
const sources=JSON.parse(await readFile(join(repo,'scripts/stack-sources.json'))),db=JSON.parse(await readFile(join(repo,'scripts/linux-db-sources.json'))),recipe=1;
await mkdir(root,{recursive:true});await mkdir(out,{recursive:true});
try{const p=JSON.parse(await readFile(join(out,'catalog.generated.json')));if(p.recipe===recipe&&[p,...p.components].every(c=>c.platform==='linux'&&c.arch==='x86_64')){for(const c of [p,...p.components]){const bytes=await readFile(join(out,c.file));if(digest(bytes)!==c.sha256)throw new Error('stale package');}console.log('Verified Linux stack cache.');process.exit(0);}}catch{/* Build or repair only our generated cache below. */}
async function download(s){const path=join(root,basename(new URL(s.url).pathname));try{const bytes=await readFile(path);if(digest(bytes)===s.sha256&&(!s.size||bytes.length===s.size))return path;}catch{/* fetch below */}
 const response=await fetch(s.url);if(!response.ok||!response.body)throw new Error(`Download failed ${s.url}: ${response.status}`);await pipeline(Readable.fromWeb(response.body),createWriteStream(path));const bytes=await readFile(path);if(digest(bytes)!==s.sha256||(s.size&&bytes.length!==s.size)){await rm(path);throw new Error(`Integrity failure ${s.url}`);}return path;}
async function extract(archive,directory){await rm(directory,{force:true,recursive:true});await mkdir(directory,{recursive:true});await run('/usr/bin/tar',['-xf',archive,'--strip-components=1','-C',directory]);}
const env={CFLAGS:'-O2 -fPIC',CXXFLAGS:'-O2 -fPIC'};
async function build(name,args,install='install'){const dir=join(root,'sources',name),key=digest(Buffer.from(JSON.stringify([recipe,sources[name],args,env])));try{if((await readFile(join(dir,'.installed'),'utf8'))===key)return;}catch{/* rebuild */}
 await extract(await download(sources[name]),dir);console.log(`Building Linux ${name}`);console.log((await run(name==='openssl'?'./Configure':'./configure',args,dir,env)).slice(-1200));await run('/usr/bin/make',['-j','4'],dir,env);await run('/usr/bin/make',[install],dir,env);await writeFile(join(dir,'.installed'),key);}
const ssl=join(deps,'openssl'),apr=join(deps,'apr'),apu=join(deps,'aprutil'),pcre=join(deps,'pcre2');
await build('openssl',['linux-x86_64',`--prefix=${ssl}`,'--libdir=lib','no-shared','no-tests','no-module'],'install_sw');
await build('apr',[`--prefix=${apr}`,'--disable-shared','--enable-static']);
await build('aprutil',[`--prefix=${apu}`,`--with-apr=${apr}`,'--disable-shared','--enable-static','--with-expat=/usr','--without-odbc','--without-pgsql','--without-mysql','--without-sqlite3','--without-ldap']);
await build('pcre2',[`--prefix=${pcre}`,'--disable-shared','--enable-static','--disable-pcre2grep','--disable-pcre2test']);
const php=join(web,'php'),httpd=join(web,'apache');
const phpDir=join(root,'sources/php'),phpKey=digest(Buffer.from(JSON.stringify([recipe,sources.php,ssl,php])));
try{if((await readFile(join(phpDir,'.installed'),'utf8'))!==phpKey)throw new Error('rebuild');await access(join(php,'sbin/php-fpm'));}catch{
 await extract(await download(sources.php),phpDir);console.log('Building Linux PHP');const phpEnv={...env,OPENSSL_CFLAGS:`-I${ssl}/include`,OPENSSL_LIBS:`-L${ssl}/lib -lssl -lcrypto`,PKG_CONFIG_PATH:join(ssl,'lib/pkgconfig')};
 await run('./configure',[`--prefix=${php}`,'--enable-fpm','--enable-cli','--disable-cgi','--without-pear','--enable-mbstring','--disable-mbregex','--with-mysqli=mysqlnd','--with-pdo-mysql=mysqlnd','--enable-sockets','--enable-bcmath','--with-openssl','--with-zlib'],phpDir,phpEnv);await run('/usr/bin/make',['-j','4'],phpDir,phpEnv);await run('/usr/bin/make',['install'],phpDir,phpEnv);await writeFile(join(phpDir,'.installed'),phpKey);
}
await build('httpd',[`--prefix=${httpd}`,`--with-apr=${apr}`,`--with-apr-util=${apu}`,`--with-pcre=${pcre}/bin/pcre2-config`,'--with-mpm=prefork','--enable-so','--enable-modules=none','--enable-mods-shared=none','--enable-mods-static=slotmem_shm watchdog unixd authn_core authn_file authz_core authz_host authz_user auth_basic access_compat alias dir mime log_config env setenvif headers expires rewrite filter deflate negotiation proxy proxy_fcgi','--enable-rewrite=yes','--enable-proxy=yes','--enable-proxy-fcgi=yes','--enable-headers=yes','--enable-expires=yes','--disable-ssl','--disable-lua','--disable-cgid']);
await rm(join(httpd,'bin/ab'),{force:true});await mkdir(join(web,'licenses'),{recursive:true});
for(const name of Object.keys(sources)){for(const notice of ['LICENSE','LICENSE.txt','COPYING','NOTICE']){try{await copyFile(join(root,'sources',name,notice),join(web,'licenses',name+'-'+notice));}catch{/* optional upstream notice filename */}}}
await writeFile(join(web,'licenses/SOURCES.json'),JSON.stringify(sources,null,2));await relocate(web);
const modules=await run(join(httpd,'bin/httpd'),['-l']);for(const name of ['unixd','authz_core','authz_host','dir','mime','proxy','proxy_fcgi'])if(!modules.includes(`mod_${name}.c`))throw new Error(`Missing Apache module ${name}`);
for(const[file,args,version]of [[join(httpd,'bin/httpd'),['-v'],'2.4.71'],[join(php,'bin/php'),['-n','-v'],'8.4.28'],[join(php,'sbin/php-fpm'),['-n','-v'],'8.4.28']])if(!(await run(file,args)).includes(version))throw new Error(`Version mismatch ${file}`);
async function pack(directory,role,version){const file=`${role}-${version.replaceAll(' / ','-').replaceAll(' ','-')}.tar.gz`;await run('/usr/bin/tar',['-czf',join(out,file),'-C',directory,'.']);const bytes=await readFile(join(out,file)),sha256=digest(bytes);return {platform:'linux',arch:'x86_64',recipe,id:`${role}-${role==='web'?'2.4.71-8.4.28':version}-${sha256.slice(0,12)}`,role,version,file,sha256,size:bytes.length};}
const metadata=await pack(web,'web','Apache 2.4.71 / PHP 8.4.28'),components=[];
for(const[role,s]of Object.entries(db)){
 const dir=join(root,role);
 if(s.buildFromSource){
  const source=join(root,'sources',role);await extract(await download(s),source);await rm(dir,{recursive:true,force:true});
  console.log('Building PostgreSQL from official sources on baseline Ubuntu22.04');
  const pgEnv={...env,PKG_CONFIG_PATH:join(ssl,'lib/pkgconfig')};
  await run('./configure',[`--prefix=${dir}`,'--without-readline','--with-icu','--with-libxml','--with-ssl=openssl',`--with-includes=${ssl}/include`,`--with-libraries=${ssl}/lib`],source,pgEnv);
  await run('/usr/bin/make',['-j','4','world-bin'],source,pgEnv);await run('/usr/bin/make',['install-world-bin'],source,pgEnv);
  await mkdir(join(dir,'licenses'),{recursive:true});await copyFile(join(source,'COPYRIGHT'),join(dir,'licenses/PostgreSQL-COPYRIGHT'));
 }else{await extract(await download(s),dir);}
 await relocate(dir);await mkdir(join(dir,'licenses'),{recursive:true});await writeFile(join(dir,'licenses/UPSTREAM.json'),JSON.stringify(s,null,2));
 for(const program of role==='mysql'?['mysqld','mysql']:['postgres','initdb','psql','pg_dump','pg_restore']){const args=role==='mysql'?['--no-defaults','--version']:['--version'];if(!(await run(join(dir,'bin',program),args)).includes(s.version))throw new Error(`Version mismatch ${program}`);}
 const p=await pack(dir,role,s.version);components.push({...p,url:`linux-x86_64/${p.file}`,stripPrefix:'',license:s.license,source:s.source,maxExpanded:1500000000,bundled:true});
}
await writeFile(join(out,'catalog.generated.json'),JSON.stringify({...metadata,components},null,2));console.log('Verified bundled Linux Web/MySQL/PostgreSQL stack.');

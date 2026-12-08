// Contributor/CI build only. The desktop installer never executes source build scripts.
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {createWriteStream} from 'node:fs';
import {access,copyFile,mkdir,readFile,rm,writeFile} from 'node:fs/promises';
import {pipeline} from 'node:stream/promises';
import {Readable} from 'node:stream';
import {basename,join,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const repo=resolve(fileURLToPath(new URL('..',import.meta.url)));
const platform=process.platform==='darwin'?'macos':process.platform;
const arch=process.arch==='arm64'?'aarch64':process.arch==='x64'?'x86_64':process.arch;
if(platform==='macos'&&arch!=='aarch64'){if(process.argv.includes('--if-supported')){console.log('No verified first-run stack for macOS Intel; building the application without installer packages.');process.exit(0);}throw new Error('The verified macOS stack currently targets Apple Silicon only.');}
if(platform==='linux'){await import('./build-linux-stack.mjs');process.exit(0);}
if(platform!=='macos'&&process.argv.includes('--if-supported')){console.log('No verified bundled stack for this platform; installer will report it as unavailable.');process.exit(0);}
if(platform!=='macos')throw new Error('The bundled source builder currently targets macOS; other platforms require their own verified package build.');
const root=join(repo,'.kubo-build','stack',`${platform}-${arch}`),sources=JSON.parse(await readFile(join(repo,'scripts/stack-sources.json'),'utf8'));
const out=join(repo,'src-tauri/resources/stack',`${platform}-${arch}`),prefix=join(root,'payload'),deps=join(root,'deps');
await mkdir(out,{recursive:true});await mkdir(root,{recursive:true});
const packageName='web-apache-2.4.71-php-8.4.28.tar.gz';
try{const catalog=JSON.parse(await readFile(join(out,'catalog.generated.json'),'utf8'));const data=await readFile(join(out,packageName));if(createHash('sha256').update(data).digest('hex')===catalog.sha256&&catalog.recipe===5){const wanted=`web-2.4.71-8.4.28-${catalog.sha256.slice(0,12)}`;if(catalog.id!==wanted){catalog.id=wanted;await writeFile(join(out,'catalog.generated.json'),JSON.stringify(catalog,null,2));}console.log('Verified bundled Apache/PHP package already built.');process.exit(0);}}catch{/* Build below. */}
try{const old=JSON.parse(await readFile(join(out,'catalog.generated.json'),'utf8'));const bytes=await readFile(join(out,packageName));if(old.version==='Apache 2.4.71 / PHP 8.4.28'&&createHash('sha256').update(bytes).digest('hex')===old.sha256){await mkdir(prefix,{recursive:true});await new Promise((ok,bad)=>{const child=spawn('/usr/bin/tar',['-xzf',join(out,packageName),'-C',prefix],{stdio:'inherit'});child.once('error',bad);child.once('exit',c=>c===0?ok():bad(new Error('Restore failed')));});}}catch{/* First build. */}
const env={...process.env,COPYFILE_DISABLE:'1',MACOSX_DEPLOYMENT_TARGET:'13.0'};
let active;
process.once('SIGTERM',()=>{active?.kill('SIGTERM');process.exitCode=1;});
async function run(program,args,cwd=root,extra={}){
 console.log(`Building: ${basename(program)} ${args.join(' ')}`);
 await new Promise((ok,bad)=>{const child=spawn(program,args,{cwd,env:{...env,...extra},stdio:['ignore','inherit','inherit']});active=child;child.once('error',bad);child.once('exit',code=>{active=null;if(code===0)ok();else bad(new Error(`${program} failed (${code})`));});});
}
async function source(name){
 const {url,sha256}=sources[name],archive=join(root,basename(new URL(url).pathname));
 let valid=false;try{valid=createHash('sha256').update(await readFile(archive)).digest('hex')===sha256;}catch{/* not cached */}
 if(!valid){const response=await fetch(url);if(!response.ok||!response.body)throw new Error(`Source download failed: ${name} (${response.status})`);await pipeline(Readable.fromWeb(response.body),createWriteStream(archive,{mode:0o600}));if(createHash('sha256').update(await readFile(archive)).digest('hex')!==sha256){await rm(archive);throw new Error(`Source SHA256 mismatch: ${name}`);}}
 const dir=join(root,'sources',name);try{await access(join(dir,'.extracted'));return dir;}catch{/* new source */}
 await rm(dir,{recursive:true,force:true});await mkdir(dir,{recursive:true});
 await run('/usr/bin/tar',['-xzf',archive,'--strip-components=1','-C',dir]);await writeFile(join(dir,'.extracted'),sha256);return dir;
}
await mkdir(deps,{recursive:true});await mkdir(prefix,{recursive:true});
const sourceDirs=Object.fromEntries(await Promise.all(Object.keys(sources).map(async name=>[name,await source(name)])));
const sdkResponse=await new Promise((ok,bad)=>{let data='';const child=spawn('/usr/bin/xcrun',['--show-sdk-path']);child.stdout.on('data',b=>data+=b);child.once('error',bad);child.once('exit',c=>c===0?ok(data.trim()):bad(new Error('Xcode SDK unavailable')));});
const common={CFLAGS:'-O2 -mmacosx-version-min=13.0',CPPFLAGS:`-isysroot ${sdkResponse}`,LDFLAGS:`-isysroot ${sdkResponse} -mmacosx-version-min=13.0`};
const openssl=join(deps,'openssl'),apr=join(deps,'apr'),apu=join(deps,'aprutil'),pcre=join(deps,'pcre2');
async function make(name,configure,args,install='install'){
 const dir=sourceDirs[name],marker=join(dir,'.installed');const key=JSON.stringify([configure,args,common]);try{if(await readFile(marker,'utf8')===key)return;}catch{/* build */}
 await run(configure,args,dir,common);await run('/usr/bin/make',['-j','4'],dir,common);await run('/usr/bin/make',[install],dir,common);await writeFile(marker,key);
}
try{await access(join(prefix,'php/sbin/php-fpm'));}catch{await make('openssl','./Configure',[arch==='aarch64'?'darwin64-arm64-cc':'darwin64-x86_64-cc',`--prefix=${openssl}`,`--openssldir=${openssl}/ssl`,'no-shared','no-tests','no-module'],'install_sw');}
await make('apr','./configure',[`--prefix=${apr}`,'--disable-shared','--enable-static']);
await make('aprutil','./configure',[`--prefix=${apu}`,`--with-apr=${apr}`,'--disable-shared','--enable-static',`--with-expat=${sdkResponse}/usr`,'--without-odbc','--without-pgsql','--without-mysql','--without-sqlite3','--without-ldap']);
await make('pcre2','./configure',[`--prefix=${pcre}`,'--disable-shared','--enable-static','--disable-pcre2grep','--disable-pcre2test']);
const php=join(prefix,'php');
const phpEnv={...common,PKG_CONFIG_PATH:join(openssl,'lib/pkgconfig'),OPENSSL_CFLAGS:`-I${openssl}/include`,OPENSSL_LIBS:`-L${openssl}/lib -lssl -lcrypto`,SQLITE_CFLAGS:`-I${sdkResponse}/usr/include`,SQLITE_LIBS:`-L${sdkResponse}/usr/lib -lsqlite3`,LIBXML_CFLAGS:`-I${sdkResponse}/usr/include/libxml2`,LIBXML_LIBS:`-L${sdkResponse}/usr/lib -lxml2`,ZLIB_CFLAGS:`-I${sdkResponse}/usr/include`,ZLIB_LIBS:`-L${sdkResponse}/usr/lib -lz`};
try{await access(join(php,'sbin/php-fpm'));}catch{
 await run('./configure',[`--prefix=${php}`,'--enable-fpm','--enable-cli','--disable-cgi','--without-pear','--enable-mbstring','--disable-mbregex','--with-mysqli=mysqlnd','--with-pdo-mysql=mysqlnd','--enable-sockets','--enable-bcmath','--with-openssl','--with-zlib',`--with-iconv=${sdkResponse}/usr`],sourceDirs.php,phpEnv);
 await run('/usr/bin/make',['-j','4'],sourceDirs.php,phpEnv);await run('/usr/bin/make',['install'],sourceDirs.php,phpEnv);
}
const apache=join(prefix,'apache');
await make('httpd','./configure',[`--prefix=${apache}`,`--with-apr=${apr}`,`--with-apr-util=${apu}`,`--with-pcre=${pcre}/bin/pcre2-config`,`--with-z=${sdkResponse}/usr`,'--with-mpm=prefork','--enable-so','--enable-modules=none','--enable-mods-shared=none','--enable-mods-static=slotmem_shm watchdog unixd authn_core authn_file authz_core authz_host authz_user auth_basic access_compat alias dir mime log_config env setenvif headers expires rewrite filter deflate negotiation proxy proxy_http proxy_fcgi','--enable-rewrite=yes','--enable-proxy=yes','--enable-proxy-http=yes','--enable-proxy-fcgi=yes','--enable-headers=yes','--enable-expires=yes','--disable-ssl','--disable-lua','--disable-cgid']);
// ApacheBench is not used by Kubo and may inherit a contributor's optional SSL library.
await rm(join(apache,'bin/ab'),{force:true});
await mkdir(join(prefix,'licenses'),{recursive:true});
for(const[name,dir]of Object.entries(sourceDirs)){for(const f of ['LICENSE','LICENSE.txt','COPYING','NOTICE']){try{await copyFile(join(dir,f),join(prefix,'licenses',`${name}-${f}`));}catch{/* Not every upstream uses the same notice name. */}}}
await writeFile(join(prefix,'licenses/SOURCES.json'),JSON.stringify(sources,null,2));
// Reject accidental Homebrew/build-prefix dynamic dependencies before producing a relocatable package.
for(const file of [join(apache,'bin/httpd'),join(php,'bin/php'),join(php,'sbin/php-fpm')]){
 await run('/usr/bin/codesign',['--force','--sign','-',file]);
 const libraries=await new Promise((ok,bad)=>{let text='';const child=spawn('/usr/bin/otool',['-L',file]);child.stdout.on('data',b=>text+=b);child.once('error',bad);child.once('exit',c=>c===0?ok(text):bad(new Error('otool failed')));});
 if(libraries.split('\n').slice(1).some(l=>l.trim()&&!l.trim().startsWith('/usr/lib/')&&!l.trim().startsWith('/System/Library/')&&!l.trim().startsWith('@')))throw new Error(`Nonportable library in ${file}: ${libraries}`);
}
const modules=await new Promise((ok,bad)=>{let value='';const child=spawn(join(apache,'bin/httpd'),['-l']);child.stdout.on('data',b=>value+=b);child.once('error',bad);child.once('exit',c=>c===0?ok(value):bad(new Error('Apache module check failed')));});
for(const module of ['unixd','authz_core','authz_host','dir','mime','log_config','proxy','proxy_http','proxy_fcgi'])if(!modules.includes(`mod_${module}.c`))throw new Error(`Missing built-in Apache module: ${module}`);
await run('/usr/bin/tar',['-czf',join(out,packageName),'-C',prefix,'.']);
const bytes=await readFile(join(out,packageName));
await writeFile(join(out,'catalog.generated.json'),JSON.stringify({platform,arch,recipe:5,id:`web-2.4.71-8.4.28-${createHash('sha256').update(bytes).digest('hex').slice(0,12)}`,version:'Apache 2.4.71 / PHP 8.4.28',file:packageName,sha256:createHash('sha256').update(bytes).digest('hex'),size:bytes.length},null,2));
console.log(`Verified native Apache/PHP package: ${join(out,packageName)}`);

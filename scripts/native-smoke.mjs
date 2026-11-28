import { spawn } from 'node:child_process';
import { mkdir, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import assert from 'node:assert/strict';
import { setTimeout } from 'node:timers/promises';

const driver = spawn('tauri-driver', ['--port', '4444'], {
  stdio: 'inherit',
  // Tauri 2 requires this only in the test process for WebKit automation.
  env: { ...process.env, TAURI_WEBVIEW_AUTOMATION: 'true' },
});
const base = 'http://127.0.0.1:4444';
let session;
async function request(path, body, method = 'POST') {
  const response = await fetch(`${base}${path}`, { method, headers: { 'Content-Type': 'application/json' },
    ...(body ? { body: JSON.stringify(body) } : {}), signal: AbortSignal.timeout(path === '/session' ? 45000 : 10000) });
  const data = await response.json();
  if (!response.ok || data.value?.error) throw new Error(JSON.stringify(data));
  return data.value;
}
async function execute(script, args = []) {
  return request(`/session/${session}/execute/sync`, { script, args });
}
try {
  for (let attempt = 0; attempt < 60; attempt++) {
    try { await request('/status', undefined, 'GET'); break; }
    catch { if (attempt === 59) throw new Error('Native driver did not start'); await setTimeout(500); }
  }
  const value = await request('/session', { capabilities: { alwaysMatch: {
    'tauri:options': { application: resolve('src-tauri/target/debug/kubo') },
  } } });
  session = value.sessionId;
  assert.ok(session, 'WebDriver session required');
  for (let attempt = 0; attempt < 120; attempt++) {
    if (await execute('return Boolean(document.querySelector(".count"))')) break;
    if (attempt === 119) throw new Error('Real installation diagnostics did not finish');
    await setTimeout(500);
  }
  const installed = await execute('return document.querySelectorAll(".service-card").length');
  assert.ok(installed > 0, 'CI must detect at least the installed Node runtime');
  assert.equal(await execute('return [...document.querySelectorAll(".service-card .badge")].every(b => b.textContent === "Detectado")'), true);
  assert.equal(await execute('return document.querySelector(".count").textContent'), `${installed} detectados`);
  assert.match(await execute('return document.body.innerText'), /linux/);
  await execute('document.querySelector("nav button[aria-label=Herramientas]").click()');
  for (let attempt = 0; attempt < 20; attempt++) {
    if (await execute('return document.querySelectorAll(".service-card").length === 7')) break;
    await setTimeout(100);
  }
  assert.equal(await execute('return document.querySelectorAll(".service-card").length'), 7, 'Tools retains the complete diagnostic report');
  assert.match(await execute('return document.body.innerText'), /Estado del servicio desconocido/);
  assert.equal(await execute('return [...document.querySelectorAll("button")].find(b => b.textContent === "Iniciar todo").disabled'), true);
  assert.equal(await execute('return document.querySelector(".brand img").naturalWidth > 0'), true);
  await execute('document.querySelector("nav button[aria-label=Inicio]").click()');
  await execute('const input = document.querySelector("input[type=search]"); const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set; setter.call(input,"node"); input.dispatchEvent(new Event("input", {bubbles:true}));');
  for (let attempt = 0; attempt < 20; attempt++) {
    if (await execute('return document.querySelectorAll(".service-card").length === 1')) break;
    await setTimeout(100);
  }
  assert.equal(await execute('return document.querySelectorAll(".service-card").length'), 1);
  assert.equal(await execute('return document.querySelector(".service-card h3").textContent'), 'Node.js');
  const screenshot = await request(`/session/${session}/screenshot`, undefined, 'GET');
  await mkdir('test-results', { recursive: true });
  await writeFile('test-results/native-linux.png', Buffer.from(screenshot, 'base64'));
  console.log('Native Linux smoke passed: real IPC, installed-only home, complete tools report, search, logo and read-only controls.');
} finally {
  if (session) await request(`/session/${session}`, undefined, 'DELETE').catch(() => {});
  driver.kill('SIGTERM');
}

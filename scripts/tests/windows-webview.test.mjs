import {test} from 'node:test';
import assert from 'node:assert/strict';
import {localDebugger} from '../windows-webview-evidence.mjs';
test('CI debugger refuses remote hosts, different ports and browser-wide targets',()=>{
 assert.equal(localDebugger('ws://127.0.0.1:9222/devtools/page/fixture',9222),'ws://127.0.0.1:9222/devtools/page/fixture');
 for(const url of ['ws://example.com:9222/devtools/page/x','ws://127.0.0.1:9223/devtools/page/x','wss://localhost:9222/devtools/page/x','ws://127.0.0.1:9222/devtools/browser/x'])assert.throws(()=>localDebugger(url,9222));
});

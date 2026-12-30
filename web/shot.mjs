// Opens dist/ in headless Chromium with software WebGL2, walks a little, and takes pictures.
// node web/shot.mjs [out-prefix] [WxH]     needs Node 22+ and chromium (or CHROMIUM=path)
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [prefix = 'web', size = '640x360'] = process.argv.slice(2);
const [width, height] = size.split('x').map(Number);
const dist = new URL('../dist/', import.meta.url);
const files = {
  '/': ['index.html', 'text/html'],
  '/game.js': ['game.js', 'text/javascript'],
  '/game_bg.wasm': ['game_bg.wasm', 'application/wasm'],
};
const server = createServer(async (request, response) => {
  const file = files[request.url];
  if (!file) return response.writeHead(404).end();
  response.writeHead(200, { 'Content-Type': file[1] }).end(await readFile(new URL(file[0], dist)));
});
await new Promise(done => server.listen(0, '127.0.0.1', done));

const profile = await mkdtemp(join(tmpdir(), 'shot-'));
const browser = spawn(process.env.CHROMIUM ?? 'chromium', [
  '--headless=new', '--no-sandbox', '--use-angle=swiftshader', '--enable-unsafe-swiftshader',
  '--ignore-gpu-blocklist', '--remote-debugging-port=0', `--user-data-dir=${profile}`,
  `--window-size=${width},${height}`, 'about:blank',
], { stdio: ['ignore', 'ignore', 'pipe'] });
const finish = async code => {
  browser.kill();
  server.close();
  await new Promise(done => setTimeout(done, 500));
  await rm(profile, { recursive: true, force: true, maxRetries: 5 }).catch(() => {});
  process.exit(code);
};
const deadline = setTimeout(() => { console.error('Gave up after 8 minutes'); finish(1); }, 480_000);

const port = await new Promise(found => {
  let text = '';
  browser.stderr.on('data', data => {
    text += data;
    const match = text.match(/127\.0\.0\.1:(\d+)\/devtools/);
    if (match) found(match[1]);
  });
});
const [page] = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).filter(t => t.type === 'page');
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise(open => { socket.onopen = open; });
const waiting = new Map();
let next = 0;
socket.onmessage = ({ data }) => {
  const { id, method, params, result } = JSON.parse(data);
  if (id) waiting.get(id)?.(result);
  if (method === 'Runtime.consoleAPICalled') {
    const text = params.args.map(a => a.value ?? a.description ?? '').join(' ').replace(/%c|color:[^;]*;?|background:[^;]*;?/g, '');
    if (['error', 'warning'].includes(params.type)) console.log(`[${params.type}]`, text.slice(0, 600));
  }
  if (method === 'Runtime.exceptionThrown') {
    const { exception, text } = params.exceptionDetails;
    const message = exception?.description ?? text;
    if (!message.includes('control flow')) console.log('[exception]', message.slice(0, 600));
  }
};
const call = (method, params = {}) => new Promise(done => {
  waiting.set(++next, done);
  socket.send(JSON.stringify({ id: next, method, params }));
});
const evaluate = async expression => (await call('Runtime.evaluate', { expression })).result?.value;
const wait = seconds => new Promise(done => setTimeout(done, seconds * 1000));
const picture = async name => {
  const { data } = await call('Page.captureScreenshot', { format: 'png' });
  await writeFile(`${prefix}-${name}.png`, Buffer.from(data, 'base64'));
};
// Counts drawn frames: on a slow computer, seconds say little.
const frames = async count => {
  const from = await evaluate('window.frames_');
  while (await evaluate('window.frames_') < from + count) await wait(0.2);
};

await call('Runtime.enable');
await call('Page.enable');
await call('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
await call('Page.navigate', { url: `http://127.0.0.1:${server.address().port}/` });
await wait(1);
await evaluate('window.frames_ = 0; (function tick() { window.frames_++; requestAnimationFrame(tick); })()');
while (!await evaluate("document.getElementById('loading').classList.contains('done')")) {
  if (await evaluate("document.getElementById('bar').hidden")) {
    console.error(await evaluate("document.getElementById('message').textContent"));
    await finish(1);
  }
  await wait(0.3);
}
await frames(4);
await picture('start');

const mouse = (type, x, y, more = {}) => call('Input.dispatchMouseEvent', { type, x, y, ...more });
const button = { button: 'left', clickCount: 1 };
// Chrome lets a click capture the mouse for five seconds. Without a graphics card a frame can take
// longer than that, so click again, as a person would; it has to work within a few tries.
const captured = () => evaluate("document.pointerLockElement?.id === 'game'");
for (let tries = 1; !await captured(); tries++) {
  if (tries > 6) {
    console.error('Six clicks did not capture the mouse');
    await finish(1);
  }
  await mouse('mousePressed', width / 2, height / 2, button);
  await mouse('mouseReleased', width / 2, height / 2, button);
  await frames(2);
  console.log(`click ${tries}: ${await captured() ? 'has' : 'does not have'} the mouse`);
}
await call('Input.dispatchKeyEvent', { type: 'keyDown', key: 'w', code: 'KeyW', windowsVirtualKeyCode: 87 });
await frames(12);
await call('Input.dispatchKeyEvent', { type: 'keyUp', key: 'w', code: 'KeyW', windowsVirtualKeyCode: 87 });
await picture('walked');
for (let i = 1; i <= 10; i++) await mouse('mouseMoved', width / 2 + i * 20, height / 2);
await frames(2);
await picture('turned');
// What Esc does in a browser: the mouse is free, and moving it must not turn the view any more.
await evaluate('document.exitPointerLock()');
await frames(3);
for (let i = 1; i <= 10; i++) await mouse('mouseMoved', width / 2 - i * 20, height / 2);
await frames(2);
await picture('released');
const start = Date.now();
await frames(3);
console.log(`${(3000 / (Date.now() - start)).toFixed(1)} frames a second`);
clearTimeout(deadline);
await finish(0);

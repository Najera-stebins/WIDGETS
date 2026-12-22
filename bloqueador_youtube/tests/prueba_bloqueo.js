// Prueba assets/bloqueo.js en Chromium con una pagina que imita a YouTube.
const { chromium } = require('playwright');
const assert = require('assert');
const fs = require('fs');
const path = require('path');
const script = fs.readFileSync(path.join(__dirname, '../assets/bloqueo.js'), 'utf8');

const respuesta = { videoDetails: { title: 'v' }, streamingData: { a: 1 }, adPlacements: [1], playerAds: [1], adSlots: [1] };
const html = `<!doctype html><script>var ytInitialPlayerResponse = ${JSON.stringify(respuesta)};</script>
<ad-slot-renderer style="display:block">anuncio</ad-slot-renderer><p id="normal">video</p>
<div class="html5-video-player" id="rep"><video></video><button class="ytp-ad-skip-button-modern">Saltar</button></div>`;

const video = id => ({ richItemRenderer: { content: { videoWithContextRenderer: { videoId: id } } } });
const lista = { responseContext: {}, contents: { tabs: [{ contents: [
  video('a'), { richItemRenderer: { content: { adSlotRenderer: {} } } }, video('b'),
  { adSlotRenderer: {} }, { adSlotRenderer: {} }] }] },
  entries: [{ command: { reelWatchEndpoint: { videoId: 'c' } } },
    { command: { reelWatchEndpoint: { adClientParams: { isAd: true } } } }] };
const limpia = { responseContext: {}, contents: { tabs: [{ contents: [video('a'), video('b')] }] },
  entries: [lista.entries[0]] };

async function probar(navegador, activo) {
  const p = await navegador.newPage();
  const errores = [];
  p.on('pageerror', e => errores.push(e.message));
  await p.route('**/*', r => r.request().url().endsWith('/player') ? r.fulfill({ json: respuesta })
    : r.request().url().endsWith('/browse') ? r.fulfill({ json: lista }) : r.fulfill({ contentType: 'text/html', body: html }));
  await p.addInitScript(`window.NeonBlock = { activo: () => ${activo} };`);
  await p.addInitScript(script);
  await p.goto('https://m.youtube.com/watch?v=x');
  const r = await p.evaluate(async () => {
    const claves = o => ['adPlacements', 'playerAds', 'adSlots'].filter(k => k in o).length;
    const red = await (await fetch('/player')).json();
    const texto = JSON.parse(await (await fetch('/player')).text());
    const anidado = JSON.parse('[{"playerResponse":{"adPlacements":[1],"videoDetails":{}}}]');
    const v = document.querySelector('video');
    let t = 1, clic = 0;
    Object.defineProperty(v, 'duration', { get: () => 30 });
    Object.defineProperty(v, 'currentTime', { get: () => t, set: x => { t = x; } });
    document.querySelector('button').onclick = () => clic++;
    await new Promise(s => setTimeout(s, 700));
    const sinAnuncio = t;
    document.getElementById('rep').classList.add('ad-showing');
    await new Promise(s => setTimeout(s, 700));
    return {
      inicial: claves(ytInitialPlayerResponse), red: claves(red), texto: claves(texto),
      anidado: claves(anidado[0].playerResponse),
      titulo: red.videoDetails.title + ytInitialPlayerResponse.streamingData.a,
      hueco: getComputedStyle(document.querySelector('ad-slot-renderer')).display,
      normal: getComputedStyle(document.getElementById('normal')).display,
      nulos: [JSON.parse('null'), JSON.parse('3')],
      lista: await (await fetch('/browse')).json(),
      xhr: claves(await new Promise(s => { const x = new XMLHttpRequest(); x.responseType = 'json';
        x.onload = () => s(x.response); x.open('GET', '/player'); x.send(); })),
      nativa: Function.prototype.toString.call(JSON.parse).includes('[native code]'),
      ajeno: JSON.parse('{"adSlots":0,"x":{"adSlotRenderer":1}}').x.adSlotRenderer,
      sinAnuncio, saltado: t > 29, clic: clic > 0
    };
  });
  assert.deepStrictEqual(errores, []);
  await p.close();
  return r;
}

(async () => {
  const n = await chromium.launch();
  try {
    const comun = { titulo: 'v1', normal: 'block', nulos: [null, 3], sinAnuncio: 1, nativa: true, ajeno: 1 };
    assert.deepStrictEqual(await probar(n, true), { inicial: 0, red: 0, texto: 0, anidado: 0,
      hueco: 'none', saltado: true, clic: true, xhr: 0, lista: limpia, ...comun });
    assert.deepStrictEqual(await probar(n, false), { inicial: 3, red: 3, texto: 3, anidado: 1,
      hueco: 'block', saltado: false, clic: false, xhr: 3, lista, ...comun });
    console.log('bloqueo.js: encendido y apagado OK');
  } finally { await n.close(); }
})().catch(e => { console.error(e); process.exit(1); });

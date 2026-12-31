// Prueba completa: programa real con dispositivos simulados y un navegador de verdad.
// Uso: cargo build --target-dir target/sim && node tests/ui.js [carpeta para capturas]
const {chromium} = require('playwright'), {spawn} = require('child_process'), fs = require('fs'), os = require('os'), path = require('path'), assert = require('assert');
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'zaza-')), brk = path.join(dir, 'romper'), shots = process.argv[2];
const KEY = 'k'.repeat(32), PORT = 47900 + process.pid % 90, URL = `http://127.0.0.1:${PORT}/?t=${KEY}`;
const start = () => spawn(path.join(__dirname, '../target/sim/debug/mixer-zaza'), {env: {...process.env, MIXER_ZAZA_DIR: dir, ZAZA_ROMPER: brk, ZAZA_PUERTO: PORT, ZAZA_CLAVE: KEY}, stdio: 'inherit'});
const sleep = ms => new Promise(r => setTimeout(r, ms));
const get = async p => (await fetch(`http://127.0.0.1:${PORT}/api/${p}`, {headers: {'X-Zaza': KEY}})).json();
const post = (p, b, h = {'X-Zaza': KEY}, port = PORT) => fetch(`http://127.0.0.1:${port}/api/${p}`, {method: 'POST', headers: h, body: JSON.stringify(b)});
const wav = f => { const b = fs.readFileSync(f), n = b.readUInt32LE(40); assert.equal(n, b.length - 44, 'cabecera WAV'); let s = 0, c = 0; for (let i = 44; i + 6 <= b.length; i += 600) { s += (b.readIntLE(i, 3) / 8388608) ** 2; c++; } return {secs: n / 288000, rms: Math.sqrt(s / c)}; };
let ok = 0; const step = async (n, f) => { try { await f(); ok++; console.log('ok   ' + n); } catch (e) { console.log('FALLO ' + n + '\n     ' + String(e.message).split('\n').slice(0, 6).join('\n     ')); process.exitCode = 1; } };

(async () => {
  let proc = start(); await sleep(900);
  const br = await chromium.launch(), pg = await br.newPage({viewport: {width: 1320, height: 800}});
  const errs = []; pg.on('pageerror', e => errs.push(e.message)); pg.on('console', m => m.type() === 'error' && !/400/.test(m.text()) && errs.push(m.text()));
  await pg.goto(URL); await pg.waitForSelector('[data-s="1"]');
  const card = i => pg.locator(`[data-s="${i}"]`);
  const cfg = async () => (await get('config')).c;
  const pick = async (i, t) => { await card(i).locator('[data-a=src]').click(); await pg.locator('#dlg .opt', {hasText: t}).first().click(); };

  await step('asigna programas a los canales', async () => {
    await pick(2, 'juego'); await pick(3, 'Spotify'); await pick(4, 'Discord'); await sleep(700);
    const c = await cfg(); assert.deepEqual(c.strips.slice(1).map(s => s.src.exe), ['juego.exe', 'Spotify.exe', 'Discord.exe']);
    const s = await get('state'); assert(s.strips.every(x => x.st.s === 'ok'), JSON.stringify(s.strips.map(x => x.st)));
  });
  await step('GRABA voz y juego sin la música', async () => {
    await pg.click('#rec'); await sleep(2600);
    if (shots) await pg.screenshot({path: shots + '/1-mezclador.png'});
    await pg.click('#rec'); await sleep(700);
    const root = path.join(dir, 'Música/Mixer Zaza'), d = path.join(root, fs.readdirSync(root)[0]), f = fs.readdirSync(d).sort();
    assert.deepEqual(f, ['1 Voz.wav', '2 Juego.wav', '3 Mezcla.wav']);
    const w = f.map(x => wav(path.join(d, x)));
    assert(w.every(x => x.secs === w[0].secs), 'todas duran lo mismo'); assert(w[0].secs > 2 && w[0].secs < 4, w[0].secs);
    assert(w.every(x => x.rms > 0.01), JSON.stringify(w));
    const s = await get('state'); assert(s.strips.find(x => x.id === 3).pk > 0.01, 'la música suena');
  });
  await step('la música sí se graba si se marca un bus', async () => {
    await pg.click('[data-a=allbus]');
    await card(3).locator('[data-a=bus]').nth(2).click(); assert.equal((await cfg()).strips[2].buses[2], true);
    await card(3).locator('[data-a=bus]').nth(2).click(); await sleep(150); assert.equal((await cfg()).strips[2].buses[2], false);
  });
  await step('el micrófono se desconecta y se recupera solo', async () => {
    const before = (await get('state')).blocks; fs.writeFileSync(brk, ''); await sleep(700);
    let s = await get('state'), m = s.strips.find(x => x.id === 1); assert.equal(m.st.s, 'mal'); assert.equal(m.st.m, 'Dispositivo desconectado');
    assert(s.strips.find(x => x.id === 2).st.s === 'ok', 'el juego sigue'); assert(s.blocks > before + 80, 'la mezcla no se para');
    await pg.waitForSelector('[data-s="1"] .st.bad');
    fs.unlinkSync(brk); await sleep(2300);
    m = (await get('state')).strips.find(x => x.id === 1); assert.equal(m.st.s, 'ok'); assert(m.st.r >= 1); let pk = 0; for (let i = 0; i < 80; i++) { pk = Math.max(pk, (await get('state')).strips.find(x => x.id === 1).pk); await sleep(25); } assert(pk > 0.05, 'vuelve a entrar sonido: ' + pk);
  });
  await step('el fader se arrastra y su posición coincide con el volumen', async () => {
    const f = card(1).locator('.v'), b = await f.boundingBox(), lim = await f.evaluate(e => [+e.min, +e.max]); assert(b.height > 120, 'alto ' + b.height);
    const y = db => b.y + 7 + (b.height - 14) * (1 - (db - lim[0]) / (lim[1] - lim[0])), x = b.x + b.width / 2;
    await pg.mouse.move(x, y(0)); await pg.mouse.down(); await pg.mouse.move(x, y(-30), {steps: 6}); await pg.mouse.up(); await sleep(250);
    const g = (await cfg()).strips[0].gain; assert(Math.abs(g + 30) < 2, 'queda en ' + g + ' con límites ' + lim); await f.dblclick(); await sleep(150);
  });
  await step('volumen, silenciar y doble clic a cero', async () => {
    await card(1).locator('.v').fill('-20'); await sleep(200); assert.equal((await cfg()).strips[0].gain, -20);
    assert.match(await card(1).locator('.db').textContent(), /−20,0/);
    await card(1).locator('.v').dblclick(); await sleep(200); assert.equal((await cfg()).strips[0].gain, 0);
    await card(1).locator('[data-a=mute]').click(); await sleep(400); await get('state'); await sleep(150); assert((await get('state')).strips[0].pk < 1e-3);
    await card(1).locator('[data-a=mute]').click();
  });
  await step('volumen que oyes de cada programa', async () => { await card(3).locator('[data-w]').fill('0.35'); await sleep(2000); const a = (await get('devices')).apps.find(a => a.exe === 'Spotify.exe'); assert(Math.abs(a.vol - 0.35) < 0.01, a.vol); });
  await step('efectos: preparar micrófono, mover, ajustar, quitar', async () => {
    await card(1).locator('[data-a=fx]').click(); await pg.click('[data-voz]'); await pg.waitForSelector('.node'); assert.equal(await pg.locator('.node').count(), 4);
    await pg.locator('.node').nth(2).locator('input[data-p=thr]').fill('-30'); await sleep(200); assert.equal((await cfg()).strips[0].chain[2].p.thr, -30);
    await pg.locator('.node').nth(1).locator('[data-do=up]').click(); await sleep(150); assert.equal((await cfg()).strips[0].chain[0].kind, 'pasoalto');
    await pg.selectOption('#fa', 'reverb'); assert.equal(await pg.locator('.node').count(), 5);
    if (shots) await pg.screenshot({path: shots + '/2-efectos.png'});
    await pg.locator('.node').nth(4).locator('[data-do=rm]').click(); assert.equal(await pg.locator('.node').count(), 4);
    await pg.click('#dlg [data-x]');
  });
  await step('bajar la música cuando hablas elige el canal correcto', async () => {
    await card(3).locator('[data-a=fx]').click(); await pg.selectOption('#fa', 'ducking'); await sleep(200);
    assert.equal((await cfg()).strips[2].chain[0].p.src, 1); assert.equal(await pg.locator('.node select option').count(), 3); await pg.click('#dlg [data-x]');
  });
  await step('voces: buscar, activar y volver', async () => {
    await card(1).locator('[data-a=voz]').click(); await pg.waitForSelector('.vx'); assert((await pg.locator('.vx').count()) >= 103);
    if (shots) await pg.screenshot({path: shots + '/3-voces.png'});
    await pg.locator('#vf').pressSequentially('demon'); assert.equal(await pg.locator('.vx').count(), 1); assert.equal(await pg.inputValue('#vf'), 'demon');
    await pg.click('.vx'); await sleep(300); let c = await cfg(); assert.equal(c.strips[0].voice, 'Demonio'); assert(c.strips[0].voice_on);
    await sleep(300); assert((await get('state')).strips[0].st.s === 'ok');
    await pg.click('[data-a=voff]'); await sleep(200); assert.equal((await cfg()).strips[0].voice_on, false);
  });
  await step('ajustes: perfil, aspecto, atajo', async () => {
    await pg.click('[data-tab=aj]'); await pg.click('[data-a=ocalls]'); await pg.fill('#pn', 'Directos/..\\x'); await pg.click('[data-a=psave]'); await sleep(300);
    assert.equal(fs.readdirSync(path.join(dir, 'perfiles')).length, 1); assert(!fs.readdirSync(path.join(dir, 'perfiles'))[0].includes('\\'));
    await pg.click('[data-skin=oceano]'); await sleep(200); assert.equal((await cfg()).skin, 'oceano');
    await pg.click('[data-a=pload]'); await sleep(400); assert.equal((await cfg()).skin, 'noche');
    await pg.click('[data-key="0"]'); await pg.keyboard.press('Control+Shift+K'); await sleep(200); assert.equal((await cfg()).hotkeys[0].keys, 'Ctrl+Shift+K');
    await pg.click('[data-key="0"]'); await pg.keyboard.press('a'); await sleep(200); assert.equal((await cfg()).hotkeys[0].keys, 'Ctrl+Shift+K');
    if (shots) await pg.screenshot({path: shots + '/4-ajustes.png', fullPage: true});
  });
  await step('móvil: control sí, ajustes del PC no', async () => {
    await pg.check('#mo'); await sleep(900); await pg.waitForSelector('.qr svg');
    const url = await pg.locator('#qr code').textContent(), t = url.split('t=')[1], h = {'X-Zaza': t};
    const ph = await br.newPage({viewport: {width: 390, height: 844}, isMobile: true, hasTouch: true}); await ph.goto(`http://127.0.0.1:47800/?t=${t}`); await ph.waitForSelector('[data-s="1"]');
    assert.equal(await ph.locator('[data-tab=aj]').isVisible(), false); await ph.locator('[data-s="2"] [data-a=mute]').tap(); await sleep(400); assert((await cfg()).strips[1].mute, 'cambia desde el móvil');
    assert.equal(await card(2).count(), 0); await pg.click('[data-tab=mix]'); assert.equal(await card(2).locator('[data-a=mute]').getAttribute('aria-pressed'), 'true');
    const over = await ph.evaluate(() => document.documentElement.scrollWidth - innerWidth); assert(over <= 0, 'se sale ' + over); if (shots) await ph.screenshot({path: shots + '/5-movil.png'});
    assert.equal((await post('set', {path: ['rec_dir'], value: '/etc'}, h, 47800)).status, 400); assert.equal((await post('set', {path: ['strips', '#1', 'src'], value: {tipo: 'nada'}}, h, 47800)).status, 400);
    assert.equal((await post('open', {what: 'rec'}, h, 47800)).status, 400); assert.equal((await post('action', {a: 'rec'}, {'X-Zaza': 'x'.repeat(32)}, 47800)).status, 403); await ph.close();
    await post('action', {a: 'mute:2'}); await post('set', {path: ['remote'], value: false}); await sleep(1500);
    await assert.rejects(fetch('http://127.0.0.1:47800/', {signal: AbortSignal.timeout(1500)}), 'debe cerrarse');
  });
  await step('sin clave no se puede hacer nada', async () => { assert.equal((await post('action', {a: 'rec'}, {})).status, 403); assert.equal((await fetch(`http://127.0.0.1:${PORT}/`)).status, 403); });
  await step('canal nuevo, mover y eliminar', async () => {
    await pg.click('[data-a=add]'); await pg.click('#dlg [data-mv="-1"]'); await sleep(200); assert.deepEqual((await cfg()).strips.map(s => s.id), [1, 2, 3, 5, 4]);
    await pg.click('#dlg [data-del]'); await sleep(300); assert.equal((await cfg()).strips.length, 4);
  });
  await step('un nombre con código no se ejecuta', async () => { await card(4).locator('.nm').fill('<img src=x onerror=1>'); await card(4).locator('.nm').blur(); await sleep(300); assert.equal(await pg.locator('main img').count(), 0); assert.equal(await card(4).locator('.nm').inputValue(), '<img src=x onerror=1>'); });
  await step('recuerda todo tras un cierre brusco', async () => {
    await sleep(1000); const a = await cfg(); proc.kill('SIGKILL'); await sleep(1500); proc = start(); await sleep(3500);
    assert.deepEqual(await cfg(), a); await sleep(800); assert.equal(await card(1).locator('.st.bad').count(), 0); assert((await get('state')).strips.every(x => x.st.s === 'ok'));
  });
  await step('20 s seguidos sin un solo corte', async () => { const a = await get('state'); await sleep(20000); const b = await get('state'); assert.deepEqual(b.strips.map(x => x.cuts), a.strips.map(x => x.cuts)); assert(Math.abs((b.blocks - a.blocks) / 200 - 20) < .3, (b.blocks - a.blocks) / 200); console.log('     reloj del micrófono: ' + b.strips[0].ppm.toFixed(0) + ' ppm (simulado +180), procesador ' + (b.load * 100).toFixed(1) + ' %'); });
  await step('sin errores en la página', async () => assert.deepEqual(errs.filter(e => !/ERR_CONNECTION|Failed to fetch/.test(e)), []));
  await br.close(); proc.kill(); fs.rmSync(dir, {recursive: true, force: true}); console.log(ok + ' pruebas correctas'); process.exit();
})();

// Prueba de la interfaz en Chromium como movil tactil. Uso: node tests/ui.js [carpeta de capturas]
const { chromium, devices } = require('playwright'), http = require('http'), fs = require('fs'), path = require('path'), a = require('assert/strict');
const W = path.join(__dirname, '../app/src/main/assets/www'), out = process.argv[2];
const srv = http.createServer((q, r) => { const f = path.join(W, q.url === '/' ? 'index.html' : path.basename(q.url)); if (!fs.existsSync(f)) { r.writeHead(404); return r.end(); } r.setHeader('Content-Type', { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript' }[path.extname(f)]); r.end(fs.readFileSync(f)); });
(async () => {
  await new Promise(r => srv.listen(0, r));
  const b = await chromium.launch(), ctx = await b.newContext({ ...devices['Pixel 7'], locale: 'es-ES', acceptDownloads: true });
  ctx.setDefaultTimeout(4000); const p = await ctx.newPage(), errs = []; p.on('pageerror', e => errs.push(e.message)); p.on('console', m => m.type() === 'error' && !/favicon/.test(m.location().url) && errs.push(m.text()));
  await p.clock.install({ time: new Date('2027-01-06T10:00:00') });
  const shot = n => out && p.screenshot({ path: path.join(out, n + '.png') });
  const st = () => p.evaluate(() => JSON.parse(localStorage.getItem('schedule-zaza')));
  const day = d => p.locator(`[data-d="${d}"]`), tick = () => p.clock.runFor(400);
  await p.goto('http://localhost:' + srv.address().port);
  const put = async (d, ...l) => { for (const x of l) { await day(d).locator('.new').fill(x); await day(d).locator('.new').press('Enter'); } };
  await put('2027-01-06', 'Repasar DNS', 'Laboratorio de Apache', 'Copia del servidor');
  await put('2027-01-07', 'Entregar práctica'); await put('2027-01-04', 'Revisar logs'); await put('', 'Montar un foro de ayuda');
  a.equal((await st()).tasks.length, 6);
  // guardar al perder el foco, sin duplicar
  await day('2027-01-08').locator('.new').fill('Sin intro'); await day('2027-01-08').locator('.new').blur(); await tick();
  a.equal(await day('2027-01-08').locator('.task').count(), 1);
  await day('2027-01-06').getByLabel('Completar Repasar DNS').tap(); a.equal((await st()).tasks[0].done, true);
  // detalle: hora, recordatorio, repeticion, color, subtareas, adjunto
  await p.getByRole('button', { name: 'Laboratorio de Apache', exact: true }).tap();
  const s = p.locator('#sheet');
  await s.getByLabel('Recordatorio').selectOption('15'); a.equal((await st()).tasks[1].time, '09:00');
  await s.getByLabel('Hora', { exact: true }).fill('18:30');
  await s.getByRole('button', { name: 'Semana', exact: true }).tap(); await s.getByRole('button', { name: 'Vie', exact: true }).tap();
  await s.getByLabel('Color #cfe0ff').tap();
  for (const x of ['Instalar', 'Crear VirtualHost']) { await s.getByPlaceholder('Añadir subtarea').fill(x); await s.getByPlaceholder('Añadir subtarea').press('Enter'); }
  await s.getByLabel('Completar Instalar').tap();
  const [fc] = await Promise.all([p.waitForEvent('filechooser'), s.getByRole('button', { name: 'Añadir archivo' }).tap()]);
  await fc.setFiles({ name: 'foto.png', mimeType: 'image/png', buffer: Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64') });
  await s.getByRole('button', { name: 'foto.png', exact: true }).waitFor(); await shot('detalle');
  let t = (await st()).tasks[1]; a.deepEqual(t.rep.days, [2, 4]); a.equal(t.subs.length, 2); a.equal(t.files.length, 1);
  a.equal(await p.evaluate(() => onBack()), true); a.equal(await p.evaluate(() => onBack()), false);
  a.equal(await day('2027-01-08').locator('.task').count(), 2); await p.evaluate(() => scrollTo(0, 0)); await shot('semana');
  // arrastrar una repeticion al jueves la separa de la serie
  const cdp = await ctx.newCDPSession(p), touch = (type, x, y) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y }] });
  await day('2027-01-06').scrollIntoViewIfNeeded(); await p.evaluate(() => scrollDay('2027-01-06'));
  const from = await day('2027-01-06').locator('.task', { hasText: 'Apache' }).boundingBox(), to = await day('2027-01-07').locator('.dh').boundingBox();
  await touch('touchStart', from.x + 60, from.y + 20); await p.clock.runFor(500); await touch('touchMove', from.x + 60, from.y + 60); await touch('touchMove', to.x + 60, to.y + 15); await shot('arrastrar'); await touch('touchEnd');
  a.equal(await day('2027-01-07').locator('.task', { hasText: 'Apache' }).count(), 1); a.equal(await day('2027-01-06').locator('.task', { hasText: 'Apache' }).count(), 0); a.equal(await day('2027-01-08').locator('.task', { hasText: 'Apache' }).count(), 1);
  await p.getByRole('button', { name: 'Deshacer' }).tap(); a.equal(await day('2027-01-06').locator('.task', { hasText: 'Apache' }).count(), 1);
  // deslizar cambia de semana
  await p.evaluate(() => scrollTo(0, 0)); await touch('touchStart', 330, 400); await touch('touchMove', 200, 402); await touch('touchMove', 80, 402); await touch('touchEnd');
  a.equal(await day('2027-01-13').count(), 1); await p.getByLabel('Ir a hoy').tap(); a.equal(await day('2027-01-06').count(), 1);
  await p.getByLabel('Vista mensual').tap(); await shot('mes'); await p.getByLabel(/^20 de enero/).tap(); a.equal(await day('2027-01-20').locator('.task').count(), 1);
  await p.getByLabel('Ir a hoy').tap(); a.equal(await p.evaluate(() => scrollY), 0); await shot('dia'); await p.evaluate(() => openDay('2027-01-20'));
  // copia, borrado y restauracion con adjunto
  await p.getByLabel('Menú').tap(); await shot('menu');
  const [dl] = await Promise.all([p.waitForEvent('download'), p.getByRole('button', { name: 'Guardar copia' }).tap()]); const file = await dl.path(), copy = fs.readFileSync(file);
  a.equal(Object.keys(JSON.parse(copy).blobs).length, 1);
  await p.getByRole('button', { name: 'Oscuro' }).tap(); await p.getByPlaceholder('Nuevo calendario').fill('Clase'); await p.getByRole('button', { name: 'Crear' }).tap();
  await p.getByRole('button', { name: 'Listo' }).tap(); a.equal(await p.locator('.task').count(), 0);
  await p.getByLabel('Menú').tap();
  const imp = async (btn, name, buffer) => { const [c] = await Promise.all([p.waitForEvent('filechooser'), p.getByRole('button', { name: btn }).tap()]); await c.setFiles({ name, mimeType: 'text/plain', buffer }); };
  await imp('Importar calendario (.ics)', 'a.ics', Buffer.from('BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:q\r\nDTSTART:20270120T120000\r\nSUMMARY:<img src=x onerror=alert(1)>\r\nEND:VEVENT\r\nEND:VCALENDAR'));
  await day('2027-01-20').locator('.task').waitFor(); a.equal(await p.locator('.task img').count(), 0); await p.evaluate(() => scrollTo(0, 0)); await shot('oscuro');
  await p.getByLabel('Menú').tap(); await imp('Restaurar copia', 'c.json', Buffer.from('{}')); await p.getByText('Ese archivo no es una copia válida').waitFor();
  await imp('Restaurar copia', 'c.json', copy); await p.getByRole('button', { name: 'Sustituir' }).tap(); await p.getByText('Copia restaurada').waitFor();
  const r = await st(); a.equal(r.cals.length, 1); a.equal(r.tasks.length, 7);
  await p.reload(); a.equal((await st()).tasks.length, 7); await p.getByLabel('Vista semanal').tap();
  await p.getByRole('button', { name: 'Laboratorio de Apache', exact: true }).first().tap(); await s.getByRole('button', { name: 'Eliminar la serie' }).tap(); a.equal((await st()).tasks.length, 6);
  a.equal(await p.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
  a.deepEqual(errs, []); console.log('Interfaz: todo correcto'); await b.close(); srv.close();
})().catch(e => { console.error(e); process.exit(1); });

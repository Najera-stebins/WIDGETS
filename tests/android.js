// Imita el puente de Android para comprobar lo que en un navegador normal no se ve. Uso: node tests/android.js
const { chromium, devices } = require('playwright'), http = require('http'), fs = require('fs'), path = require('path');
const W = path.join(__dirname, '../app/src/main/assets/www');
const srv = http.createServer((q, r) => { const f = path.join(W, q.url === '/' ? 'index.html' : path.basename(q.url)); if (!fs.existsSync(f)) { r.writeHead(404); return r.end(); } r.setHeader('Content-Type', { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript' }[path.extname(f)]); r.end(fs.readFileSync(f)); });
(async () => {
  await new Promise(r => srv.listen(0, r)); const b = await chromium.launch(); let bad = 0;
  const check = async (name, fn, init) => {
    const ctx = await b.newContext({ ...devices['Pixel 7'], locale: 'es-ES' }); ctx.setDefaultTimeout(2500);
    const p = await ctx.newPage(), errs = []; p.on('pageerror', e => errs.push(e.message));
    await p.clock.install({ time: new Date('2027-01-06T10:00:00') });
    await p.addInitScript(() => {
      const log = window.calls = [], g = k => sessionStorage.getItem(k);
      window.Zaza = new Proxy({ load: () => g('disk') || '', loadPrevious: () => g('prev') || '', store: j => { sessionStorage.setItem('disk', j); return true; }, notificationsEnabled: () => g('notif') !== 'no' }, { get: (o, k) => (...a) => { log.push([k, ...a]); return o[k] && o[k](...a); } });
    });
    if (init) await p.addInitScript(init);
    try {
      await p.goto('http://localhost:' + srv.address().port); await fn(p);
      if (errs.length) throw new Error(errs.join()); console.log('ok   ', name);
    } catch (e) { bad++; console.log('FALLO', name, '|', e.message.split('\n')[0]); }
    await ctx.close();
  };
  const eq = (x, y) => { if (JSON.stringify(x) !== JSON.stringify(y)) throw new Error(JSON.stringify(x) + ' != ' + JSON.stringify(y)); };
  const neu = (p, d) => p.locator(`[data-d="${d}"] .new`), hide = p => p.evaluate(() => { Object.defineProperty(document, 'hidden', { value: true, configurable: true }); document.dispatchEvent(new Event('visibilitychange')); });
  const last = (p, k) => p.evaluate(k => { const l = calls.filter(c => c[0] === k); return l.length ? l[l.length - 1] : null; }, k);
  const add = async (p, d, t) => { await neu(p, d).fill(t); await neu(p, d).press('Enter'); };
  const seed = o => `if(!sessionStorage.getItem('disk'))sessionStorage.setItem('disk',${JSON.stringify(JSON.stringify({ cals: [{ id: 'c', name: 'P' }], active: 'c', tasks: o }))})`;

  await check('la tecla Intro del teclado no salta al dia siguiente', async p => { eq(await neu(p, '2027-01-06').getAttribute('enterkeyhint'), 'enter'); });
  await check('tocar otro dia mientras escribes no cierra el teclado', async p => {
    await neu(p, '2027-01-06').fill('Uno'); await neu(p, '2027-01-07').focus(); await p.keyboard.type('Do'); await p.clock.runFor(300); await p.keyboard.type('s');
    eq(await neu(p, '2027-01-07').inputValue(), 'Dos'); eq(await p.locator('.task').count(), 1); });
  await check('salir de la app con texto a medias lo guarda', async p => { await neu(p, '2027-01-06').fill('A medias'); await hide(p); eq(JSON.parse((await last(p, 'store'))[1]).tasks.length, 1); });
  await check('los datos se escriben en disco al momento', async p => { await add(p, '2027-01-06', 'X'); eq(JSON.parse((await last(p, 'store'))[1]).tasks[0].title, 'X'); await p.reload(); eq(await p.locator('.task').count(), 1); });
  await check('conserva las tareas de la version 1.0', async p => { eq(await p.locator('.task').count(), 1); }, `localStorage.setItem('schedule-zaza','${JSON.stringify({ cals: [{ id: 'c', name: 'P' }], tasks: [{ id: 'a', title: 'Vieja', cal: 'c', date: '2027-01-06' }] })}')`);
  await check('salir enseguida no pierde el recordatorio', async p => {
    await p.getByRole('button', { name: 'X', exact: true }).tap(); await p.getByLabel('Recordatorio').selectOption('0'); await p.getByLabel('Hora', { exact: true }).fill('12:00'); await hide(p);
    eq(JSON.parse((await last(p, 'setReminders'))[1]).map(r => [r.at, r.id, r.day]), [['2027-01-06T12:00', 'a', '2027-01-06']]); }, seed([{ id: 'a', title: 'X', cal: 'c', date: '2027-01-06' }]));
  await check('avisa si la hora del recordatorio ya ha pasado', async p => { await p.getByRole('button', { name: 'X', exact: true }).tap(); await p.getByLabel('Recordatorio').selectOption('0'); await p.getByText('ya ha pasado').waitFor(); }, seed([{ id: 'a', title: 'X', cal: 'c', date: '2027-01-06' }]));
  await check('avisa si las notificaciones estan bloqueadas', async p => { await p.getByLabel('Menú').tap(); await p.getByText('Las notificaciones están bloqueadas').waitFor(); }, `sessionStorage.setItem('notif','no')`);
  await check('subtarea: pasar a Notas no pierde el foco', async p => {
    await p.getByRole('button', { name: 'X', exact: true }).tap(); await p.getByPlaceholder('Añadir subtarea').fill('s'); await p.getByLabel('Notas').focus(); await p.keyboard.type('ho'); await p.clock.runFor(300); await p.keyboard.type('la');
    eq(await p.getByLabel('Notas').inputValue(), 'hola'); eq(await p.getByLabel('Subtarea', { exact: true }).count(), 1); }, seed([{ id: 'a', title: 'X', cal: 'c', date: '2027-01-06' }]));
  await check('tocar la notificacion abre el dia de la tarea', async p => { await p.evaluate(() => openTask('a', '2027-03-10')); eq(await p.locator('[data-d="2027-03-10"] .task').count(), 1); await p.evaluate(() => openTask('no', 'x')); }, seed([{ id: 'a', title: 'X', cal: 'c', date: '2027-03-10' }]));
  await check('buscar', async p => { await p.getByLabel('Menú').tap(); await p.getByRole('button', { name: 'Buscar tareas' }).tap(); await p.getByPlaceholder('Buscar tareas').fill('practica'); await p.getByRole('button', { name: /Entregar Práctica/ }).tap(); eq(await p.locator('[data-d="2027-05-03"] .task').count(), 2); }, seed([{ id: 'a', title: 'Entregar Práctica', cal: 'c', date: '2027-05-03' }, { id: 'b', title: 'Otra', cal: 'c', date: '2027-05-03' }]));
  await check('duplicar tarea', async p => { await p.getByRole('button', { name: 'X', exact: true }).tap(); await p.getByRole('button', { name: 'Duplicar' }).tap(); eq(await p.locator('.task').count(), 2); }, seed([{ id: 'a', title: 'X', cal: 'c', date: '2027-01-06', subs: [{ id: 's', t: 'q' }] }]));
  await check('pasar pendientes a hoy, a mano y automatico', async p => {
    await p.getByLabel('Menú').tap(); await p.getByRole('button', { name: 'Pasar pendientes a hoy' }).tap(); eq(await p.locator('.today .task').count(), 1); await p.getByRole('button', { name: 'Deshacer' }).tap(); eq(await p.locator('.today .task').count(), 0);
    await p.getByLabel('Menú').tap(); await p.getByRole('button', { name: /Hacerlo cada día/ }).tap(); await p.reload(); eq(await p.locator('.today .task').count(), 1); }, seed([{ id: 'a', title: 'X', cal: 'c', date: '2027-01-04' }, { id: 'b', title: 'Hecha', cal: 'c', date: '2027-01-04', done: true }, { id: 'r', title: 'Serie', cal: 'c', date: '2027-01-04', rep: { freq: 'week', n: 1 } }]));
  await check('imprimir y widget', async p => { await p.getByLabel('Menú').tap(); await p.getByRole('button', { name: 'Imprimir o guardar en PDF' }).tap(); await p.clock.runFor(500); eq((await last(p, 'print'))[0], 'print'); const w = JSON.parse((await last(p, 'setWidget'))[1]); eq(w['2027-01-06'], ['09:00 X']); eq(Object.keys(w).length, 30); }, seed([{ id: 'a', title: 'X', cal: 'c', date: '2027-01-06', time: '09:00' }]));
  const X = [{ id: 'a', title: 'X', cal: 'c', date: '2027-01-06' }], open = p => p.getByRole('button', { name: 'X', exact: true }).first().tap(), disk = async p => JSON.parse(await p.evaluate(() => sessionStorage.getItem('disk')));
  await check('Intro funciona con el texto predictivo', async p => { await neu(p, '2027-01-06').fill('Y'); await neu(p, '2027-01-06').evaluate(e => e.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', isComposing: true, bubbles: true }))); eq(await p.locator('.task').count(), 1); });
  await check('cambiar de semana escribiendo no pierde el texto', async p => { await neu(p, '2027-01-06').fill('Y'); await p.evaluate(() => go(1)); await p.evaluate(() => go(-1)); eq(await p.locator('.task').count(), 1); });
  await check('tras editar el intervalo, el primer toque en Listo funciona', async p => { await open(p); await p.getByRole('button', { name: 'Día', exact: true }).tap(); await p.getByLabel('Intervalo').focus(); await p.keyboard.press('Control+A'); await p.keyboard.type('3'); await p.getByRole('button', { name: 'Listo' }).tap(); eq(await p.locator('#sheet').isHidden(), true); eq((await disk(p)).tasks[0].rep.n, 3); }, seed(X));
  await check('borrar el ultimo dia de una serie borra la serie', async p => { await open(p); await p.getByRole('button', { name: 'Eliminar este día' }).tap(); eq((await disk(p)).tasks.length, 0); }, seed([{ ...X[0], rep: { freq: 'day', n: 1, until: '2027-01-06' } }]));
  await check('vista de dia: abrir, pasar de dia, recordar y volver', async p => {
    await p.getByLabel('Vista diaria').tap(); eq(await p.locator('.day').count(), 1); eq(await p.locator('.task').count(), 1);
    await p.getByLabel('Siguiente').tap(); eq(await p.locator('[data-d="2027-01-07"]').count(), 1); await add(p, '2027-01-07', 'Z'); eq(await p.locator('.task').count(), 1);
    for (let i = 0; i < 4; i++) await p.getByLabel('Siguiente').tap(); eq(await p.locator('.strip .on b').textContent(), '11');
    await p.getByLabel('Ver Mié 13').tap(); eq(await p.locator('[data-d="2027-01-13"]').count(), 1); await p.getByLabel('Ir a hoy').tap(); eq(await p.locator('[data-d="2027-01-06"] .task').count(), 1);
    await p.reload(); eq(await p.locator('.day').count(), 1); eq(await p.evaluate(() => onBack()), false);
    await p.getByLabel('Vista semanal').tap(); await p.getByLabel('Abrir Jue 7').tap(); eq(await p.locator('.day').count(), 1); eq(await p.evaluate(() => onBack()), true); eq(await p.locator('.day').count(), 8); }, seed(X));
  await check('anadir widget, y ayuda si el movil no lo permite', async p => {
    await p.getByLabel('Menú').tap(); await p.getByRole('button', { name: 'Añadir widget a la pantalla de inicio' }).tap(); eq((await last(p, 'addWidget'))[0], 'addWidget'); await p.getByText('Añadir el widget a mano').waitFor(); });
  const vis = l => l.evaluate(e => { const r = e.getBoundingClientRect(), h = document.querySelector('header').getBoundingClientRect().bottom; return r.bottom <= innerHeight && (r.top >= h || !!e.closest('#sheet')); });
  await check('con el teclado abierto se ve siempre lo que escribes', async p => { await p.setViewportSize({ width: 412, height: 400 }); await neu(p, '2027-01-06').tap(); for (let i = 0; i < 9; i++) await add(p, '2027-01-06', 'n' + i); eq(await vis(neu(p, '2027-01-06')), true); });
  await check('con el teclado abierto se ve la subtarea nueva', async p => { await p.setViewportSize({ width: 412, height: 400 }); await open(p); const q = p.getByPlaceholder('Añadir subtarea'); await q.tap(); for (let i = 0; i < 9; i++) { await p.keyboard.type('s' + i); await p.keyboard.press('Enter'); } eq(await vis(q), true); eq((await disk(p)).tasks[0].subs.length, 9); }, seed(X));
  await check('un titulo largo se lee entero en el detalle', async p => { await p.locator('.task .tt').tap(); eq(await p.getByLabel('Título').evaluate(e => e.scrollHeight <= e.clientHeight + 1), true); await p.getByLabel('Notas').fill('l\n'.repeat(12)); eq(await p.getByLabel('Notas').evaluate(e => e.scrollHeight <= e.clientHeight + 1), true); }, seed([{ ...X[0], title: 'Configurar el servidor de correo con Postfix y Dovecot y comprobar los registros DNS del dominio' }]));
  await check('datos danados: recupera la copia automatica', async p => { eq(await p.locator('.task').count(), 1); await p.getByText('copia automática').waitFor(); }, `sessionStorage.setItem('disk','{roto');sessionStorage.setItem('prev',${JSON.stringify(JSON.stringify({ cals: [{ id: 'c', name: 'P' }], tasks: X }))})`);
  await check('arrastrar a un dia de la tira en la vista de dia', async p => {
    await p.getByLabel('Vista diaria').tap(); const cdp = await p.context().newCDPSession(p), t = (type, q) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: q ? [q] : [] }), c = async l => { const r = await l.boundingBox(); return { x: r.x + 20, y: r.y + r.height / 2 }; };
    const f = await c(p.locator('.task .tt')), g = await c(p.getByLabel('Ver Vie 8')); await t('touchStart', f); await p.clock.runFor(500); await t('touchMove', { x: f.x, y: f.y - 30 }); await t('touchMove', g); await t('touchEnd'); eq((await disk(p)).tasks[0].date, '2027-01-08'); }, seed(X));
  for (const w of [320, 360]) await check('la cabecera cabe en ' + w + ' px', async p => { await p.setViewportSize({ width: w, height: 700 }); await p.evaluate(() => { week = '2027-08-30'; render(); }); eq(await p.evaluate(() => { const h = document.querySelector('h1'); return h.scrollWidth <= h.clientWidth && document.documentElement.scrollWidth <= innerWidth; }), true); });
  await b.close(); srv.close(); process.exit(bad ? 1 : 0);
})();

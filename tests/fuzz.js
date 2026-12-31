// Usuario aleatorio, carga, letra grande y repeticiones al azar. Uso: node tests/fuzz.js [semillas]
const { chromium, devices } = require('playwright'), http = require('http'), fs = require('fs'), path = require('path');
const W = path.join(__dirname, '../app/src/main/assets/www'), C = require(path.join(W, 'core.js'));
let bad = 0; const fail = (n, m) => { bad++; console.log('FALLO', n, '|', String(m).slice(0, 400)); };
const rng = s => () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; };

// 1. Repeticiones: exportar e importar .ics debe dar los mismos dias
{ const r = rng(7), int = n => Math.floor(r() * n); let n = 0;
  for (let i = 0; i < 1500 && n < 3; i++) {
    const t = { id: 'x' + i, cal: 'c', title: 'T', date: C.add('2026-01-01', int(800)), order: 0, skip: [], doneDates: [], subs: [], time: int(2) ? '10:00' : null, remind: null };
    t.rep = { freq: ['day', 'week', 'month', 'year'][int(4)], n: 1 + int(4), days: [], until: int(2) ? C.add(t.date, int(900)) : null };
    if (t.rep.freq === 'week') t.rep.days = [0, 1, 2, 3, 4, 5, 6].filter(() => r() < .4);
    C.alignStart(t); if (!C.occurs(t, t.date)) { fail('inicio', JSON.stringify(t)); n++; }
    if (int(3) === 0) t.skip.push(C.add(t.date, int(40)));
    { const f = C.add(t.date, int(600) - 100), e = C.add(f, 200), l = []; for (let d = f; d <= e; d = C.add(d, 1)) if (C.occurs(t, d)) l.push(d); if (JSON.stringify(l) !== JSON.stringify(C.between(t, f, e))) { fail('between ' + f, JSON.stringify(t)); n++; } }
    const b = C.fromICS(C.toICS([t])).tasks[0];
    for (let k = 0, d = C.add(t.date, -3); k < 1500; k++, d = C.add(d, 1)) if (C.occurs(t, d) !== C.occurs(b, d)) { fail('ics ' + d, C.toICS([t]).match(/RRULE.*/)[0] + ' ' + t.date + ' ' + JSON.stringify(b.rep)); n++; break; }
  } }

const srv = http.createServer((q, r) => { const f = path.join(W, q.url === '/' ? 'index.html' : path.basename(q.url)); if (!fs.existsSync(f)) { r.writeHead(404); return r.end(); } r.setHeader('Content-Type', { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript' }[path.extname(f)]); r.end(fs.readFileSync(f)); });
(async () => {
  await new Promise(r => srv.listen(0, r)); const b = await chromium.launch(), url = 'http://localhost:' + srv.address().port;
  const page = async (seed, w = 360) => {
    const ctx = await b.newContext({ ...devices['Pixel 7'], viewport: { width: w, height: 740 }, locale: 'es-ES' }), p = await ctx.newPage(); p.errs = []; p.on('pageerror', e => p.errs.push(e.stack.split('\n').slice(0, 3).join(' ')));
    await p.addInitScript(s => { if (s && !sessionStorage.getItem('disk')) sessionStorage.setItem('disk', s); window.Zaza = new Proxy({ load: () => sessionStorage.getItem('disk') || '', store: j => { sessionStorage.setItem('disk', j); return true; }, notificationsEnabled: () => true, addWidget: () => false }, { get: (o, k) => (...a) => o[k] && o[k](...a) }); }, seed && JSON.stringify(seed));
    await p.goto(url); return p;
  };
  // 2. Usuario aleatorio
  await Promise.all([1, 2, 3, 4].slice(0, +process.argv[2] || 4).map(async s => {
    const p = await page();
    const res = await p.evaluate(async s => {
      const r = () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; }, int = n => Math.floor(r() * n), log = [];
      const check = () => {
        const disk = JSON.stringify(Core.cleanState(JSON.parse(sessionStorage.getItem('disk') || JSON.stringify(S)))), mem = JSON.stringify(Core.cleanState(JSON.parse(JSON.stringify(S))));
        if (disk !== mem) return 'disco distinto de memoria';
        if (new Set(S.tasks.map(t => t.id)).size !== S.tasks.length) return 'id repetido';
        const ghost = S.tasks.find(t => t.rep && !Core.hasDays(t)); if (ghost) return 'serie invisible ' + JSON.stringify(ghost);
        const start = S.tasks.find(t => t.rep && !(t.skip.includes(t.date)) && !Core.occurs(t, t.date)); if (start) return 'inicio invalido ' + JSON.stringify(start);
        if ($('#sheet').hidden && view !== 'month') { const days = view === 'day' ? [dayRef] : [0, 1, 2, 3, 4, 5, 6].map(i => Core.add(week, i)).concat([null]); const n = days.reduce((k, d) => k + Core.forDay(S.tasks, S.active, d).length, 0); if (document.querySelectorAll('.task').length !== n) return 'pantalla con ' + document.querySelectorAll('.task').length + ' tareas y datos con ' + n; }
        if (document.documentElement.scrollWidth > innerWidth) return 'desborda a lo ancho';
        return null;
      };
      const end = performance.now() + 14000; let n = 0;
      while (performance.now() < end) {
        const els = [...document.querySelectorAll($('#sheet').hidden ? 'header button,main button,main input,#toast button' : '#sheet button,#sheet input,#sheet textarea,#sheet select')].filter(e => e.offsetParent && !/archivo|Importar|Restaurar|Exportar|Guardar copia|Compartir|Imprimir/.test(e.textContent) && e.type !== 'color');
        const e = els[int(els.length)]; if (!e) break;
        log.push((e.getAttribute('aria-label') || e.placeholder || e.textContent || e.className).slice(0, 30)); if (log.length > 14) log.shift(); n++;
        if (e.tagName === 'SELECT') { e.selectedIndex = int(e.options.length); e.dispatchEvent(new Event('change', { bubbles: true })); }
        else if (e.tagName === 'INPUT' || e.tagName === 'TEXTAREA') {
          e.focus(); const v = e.type === 'date' ? (int(6) ? Core.add(today, int(60) - 20) : '') : e.type === 'time' ? (int(6) ? '0' + int(9) + ':15' : '') : e.type === 'number' ? String(int(5)) : 'T' + n; e.value = v;
          e.dispatchEvent(new Event('input', { bubbles: true })); if (['date', 'time', 'number'].includes(e.type)) e.dispatchEvent(new Event('change', { bubbles: true }));
          if (int(2)) e.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); else if (int(2)) e.blur();
        } else e.click();
        if (int(12) === 0) onBack();
        if (int(4) === 0) { await new Promise(r => setTimeout(r, int(3) ? 0 : 230)); }
        const c = check(); if (c) return { n, c, log };
      }
      return { n, tasks: S.tasks.length };
    }, s * 977 + (+process.argv[3] || 0));
    if (res.c || p.errs.length) fail('usuario ' + s, JSON.stringify(res) + ' ' + (p.errs[0] || '')); else console.log('ok    usuario', s, res.n, 'acciones,', res.tasks, 'tareas');
    await p.context().close();
  }));
  // 3. Carga
  const r = rng(3), int = n => Math.floor(r() * n), big = { cals: [{ id: 'c', name: 'P' }], active: 'c', tasks: [] }, td = C.localYmd(new Date());
  for (let i = 0; i < 3000; i++) big.tasks.push({ id: 't' + i, title: 'Tarea ' + i, cal: 'c', date: C.add(td, int(700) - 350), time: '10:00', remind: 0, order: i, rep: i % 15 ? null : { freq: ['day', 'week', 'month'][i % 3], n: 1 + i % 5, days: [] } });
  let p = await page(big);
  const ms = await p.evaluate(() => { const t = f => { const a = performance.now(); f(); return Math.round(performance.now() - a); }; return { semana: t(render), guardar: t(save), avisos: t(syncReminders), mes: t(() => setView('month')), buscar: t(() => Core.search(S.tasks, 'tarea 29')) }; });
  console.log('carga (ms):', JSON.stringify(ms)); if (Object.values(ms).some(x => x > 250)) fail('carga', 'demasiado lento'); await p.context().close();
  // 4. Letra grande de Android (escala el texto) y pantalla estrecha
  p = await page({ cals: [{ id: 'c', name: 'Calendario con un nombre muy largo de verdad' }], active: 'c', tasks: [{ id: 'a', title: 'Palabralarguisimasinningunespacioparaversidesbordalapantalla', cal: 'c', date: td, time: '10:00', remind: 0, notes: 'x', subs: [{ t: 'Otralarguisimapalabrasinespaciosparaversidesborda' }], files: [{ id: 'f', name: 'archivo_con_un_nombre_larguisimo_sin_espacios_para_probar.pdf' }] }] }, 320);
  await p.evaluate(() => { document.querySelectorAll('style,link').length; const s = document.createElement('style'); s.textContent = '*{font-size:max(1em,1em)}'; document.documentElement.style.webkitTextSizeAdjust = '150%'; });
  for (const [n, f] of [['dia', () => setView('day')], ['mes', () => setView('month')], ['semana', () => setView('week')], ['detalle', () => taskSheet('a', today)], ['menu', () => { closeSheet(); menu(); }], ['buscar', () => { closeSheet(); searchSheet(); }]]) {
    await p.evaluate(f); const o = await p.evaluate(() => { const q = document.querySelector('.panel'); return document.documentElement.scrollWidth > innerWidth || (q && q.scrollWidth > q.clientWidth); }); if (o) fail('desborda', n);
  }
  if (p.errs.length) fail('errores', p.errs[0]);
  await b.close(); srv.close(); console.log(bad ? bad + ' fallos' : 'Aleatorias: todo correcto'); process.exit(bad ? 1 : 0);
})();

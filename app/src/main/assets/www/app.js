'use strict';
const C = Core, N = window.Zaza || null; // Zaza: puente con Android. En un navegador no existe.
const $ = s => document.querySelector(s);
const MES = ['enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio', 'julio', 'agosto', 'septiembre', 'octubre', 'noviembre', 'diciembre'];
const DIA = ['Lun', 'Mar', 'Mié', 'Jue', 'Vie', 'Sáb', 'Dom'];
const COLORS = ['#ffd9d6', '#ffe8b8', '#fff6a8', '#d3f2c9', '#c8eef0', '#cfe0ff', '#e6d6ff', '#ffd3ec'];
const ACCENTS = ['#3b5bfd', '#e5484d', '#e07b00', '#189a5b', '#8e4ec6', '#0e8fb3'];
const THEMES = { light: ['Claro', '#ffffff', 0], dark: ['Oscuro', '#141414', 1], crema: ['Crema', '#fbf6ea', 0], oceano: ['Océano', '#eef6fa', 0], bosque: ['Bosque', '#16211b', 1] };
const MAXFILE = 10 * 1024 * 1024;
const ICON = { left: 'M15 5l-7 7 7 7', right: 'M9 5l7 7-7 7', menu: 'M4 7h16M4 12h16M4 17h16', rep: 'M4 11a7 7 0 0 1 12-5l3 3M19 4v5h-5M20 13a7 7 0 0 1-12 5l-3-3M5 20v-5h5', bell: 'M6 16V11a6 6 0 0 1 12 0v5l2 2H4zM10 21h4', clip: 'M20 11l-8 8a5 5 0 0 1-7-7l8-8a3.5 3.5 0 0 1 5 5l-8 8a2 2 0 0 1-3-3l7-7', x: 'M6 6l12 12M18 6L6 18', note: 'M5 6h14M5 11h14M5 16h8' };

function el(tag, props, ...kids) {
  const e = document.createElement(tag);
  for (const k in props || {}) {
    const v = props[k];
    if (v == null || v === false) continue;
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'class') e.className = v;
    else if (k === 'style' || k.includes('-')) e.setAttribute(k, v);
    else e[k] = v;
  }
  e.append(...kids.flat(Infinity).filter(k => k != null && k !== false));
  return e;
}
function icon(n) {
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), p = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  s.setAttribute('viewBox', '0 0 24 24'); s.setAttribute('aria-hidden', 'true'); p.setAttribute('d', ICON[n]); s.append(p); return s;
}
const ib = (n, label, fn) => el('button', { class: 'ic', 'aria-label': label, onclick: fn }, icon(n));

/* ---------- Datos ---------- */
const KEY = 'schedule-zaza';
let S, broken = null;
// En Android los datos van a un archivo propio: localStorage tarda segundos en llegar al disco y se perderian cambios.
const rawState = (N && N.load()) || localStorage.getItem(KEY);
try { S = rawState ? C.cleanState(JSON.parse(rawState)) : null; }
catch (e) {
  broken = 'No se han podido leer los datos guardados';
  try { S = C.cleanState(JSON.parse(N.loadPrevious())); broken += '. Se ha recuperado la copia automática del último día que usaste la app'; } catch (x) { S = null; }
  try { localStorage.setItem(KEY + '-danado', rawState); } catch (x) { /* sin espacio */ } }
if (!S) S = { v: 1, cals: [{ id: 'c1', name: 'Personal' }], active: 'c1', tasks: [], settings: { theme: 'light', accent: null, roll: false, view: 'week' } };
let today = C.localYmd(new Date()), week = C.weekStart(today), view = S.settings.view, monthRef = today, dayRef = today, remTimer;

function save() {
  $('#toast').hidden = true; // un cambio nuevo invalida el Deshacer anterior
  let ok = true;
  try { const j = JSON.stringify(S); if (N) ok = N.store(j); else localStorage.setItem(KEY, j); } catch (e) { ok = false; }
  if (!ok) { toast('No se ha podido guardar el último cambio. Comprueba el espacio libre'); return false; }
  clearTimeout(remTimer); remTimer = setTimeout(syncReminders, 250);
  return true;
}
function syncReminders() {
  clearTimeout(remTimer); if (!N) return;
  N.setReminders(JSON.stringify(C.reminders(S.tasks, new Date())));
  N.setWidget(JSON.stringify(C.agenda(S.tasks, today, 30, S.settings.roll)));
}
function commit() { save(); render(); }
function undoable(msg, fn) {
  const before = JSON.stringify(S); fn(); commit();
  toast(msg, 'Deshacer', () => { closeSheet(); S = JSON.parse(before); applyTheme(); commit(); });
}
let toastT;
function toast(msg, action, fn) {
  const t = $('#toast'); t.replaceChildren(el('span', {}, msg), action ? el('button', { onclick: () => { t.hidden = true; fn(); } }, action) : '');
  t.hidden = false; clearTimeout(toastT); toastT = setTimeout(() => t.hidden = true, action ? 6000 : 3500);
}
const newTask = (title, date) => ({ id: C.uid(), uid: null, cal: S.active, date, title, done: false, doneDates: [], skip: [], color: null, notes: '', subs: [], rep: null, time: null, remind: null, files: [], order: S.tasks.reduce((m, t) => Math.max(m, t.order), 0) + 1 });

// Los adjuntos van en IndexedDB porque localStorage solo admite unos 5 MB.
let dbp;
const db = () => dbp || (dbp = new Promise((ok, no) => { const r = indexedDB.open('zaza', 1); r.onupgradeneeded = () => r.result.createObjectStore('files'); r.onsuccess = () => ok(r.result); r.onerror = () => { dbp = null; no(r.error); }; }));
async function files(mode, fn) {
  const tx = (await db()).transaction('files', mode), r = fn(tx.objectStore('files'));
  return new Promise((ok, no) => { tx.oncomplete = () => ok(r && r.result); tx.onerror = tx.onabort = () => no(tx.error); });
}
const getFile = id => files('readonly', s => s.get(id));
const dataUrl = b => new Promise((ok, no) => { const r = new FileReader(); r.onload = () => ok(r.result); r.onerror = no; r.readAsDataURL(b); });
function fromDataUrl(u) {
  const m = /^data:([^;,]*)[^,]*;base64,(.*)$/s.exec(u), bin = atob(m[2]), a = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) a[i] = bin.charCodeAt(i);
  return new Blob([a], { type: m[1] });
}
async function cleanFiles() { // borra adjuntos que ya no usa ninguna tarea
  const used = new Set(S.tasks.flatMap(t => t.files.map(f => f.id)));
  const keys = await files('readonly', s => s.getAllKeys());
  await files('readwrite', s => { keys.filter(k => !used.has(k)).forEach(k => s.delete(k)); });
}
async function saveOut(name, blob) {
  if (N) { N.saveFile(name, blob.type || 'application/octet-stream', (await dataUrl(blob)).split(',')[1] || ''); return; }
  const u = URL.createObjectURL(blob); el('a', { href: u, download: name }).click(); setTimeout(() => URL.revokeObjectURL(u), 5000);
}
window.onSaved = ok => toast(ok ? 'Archivo guardado' : 'No se ha guardado el archivo');
function pick(accept, fn) {
  const p = $('#pick'); p.value = ''; p.accept = accept; p.onchange = () => p.files[0] && fn(p.files[0]); p.click();
}

/* ---------- Pantalla principal ---------- */
function applyTheme() {
  const g = S.settings, t = THEMES[g.theme] ? g.theme : 'light';
  document.documentElement.dataset.theme = t;
  document.documentElement.style.setProperty('--accent', g.accent || (THEMES[t][2] ? '#8ea2ff' : '#3b5bfd'));
  if (N) N.setBars(THEMES[t][1], !!THEMES[t][2]);
}
// Al redibujar se conserva el texto a medio escribir y el foco, para que no se cierre el teclado.
function keepTyping(draw) {
  const f = document.activeElement, on = f && f.classList.contains('new');
  if (!on) return draw();
  const d = f.closest('.day').dataset.d, v = f.value, at = f.selectionStart;
  f.dead = true; draw();
  const n = document.querySelector('[data-d="' + d + '"] .new');
  if (n) { n.value = v; n.focus({ preventScroll: true }); n.setSelectionRange(at, at); }
  else if (v.trim()) { S.tasks.push({ ...newTask(v.trim(), d || null), cal: f.cal }); save(); } // ese dia ya no esta en pantalla
}
// Con el teclado abierto el campo puede quedar debajo al bajar una linea.
function reveal() { const f = document.activeElement; if (f && f.tagName === 'INPUT') f.scrollIntoView({ block: 'nearest' }); }
const grow = e => { e.style.height = 'auto'; e.style.height = e.scrollHeight + 2 + 'px'; };
const cap = s => s[0].toUpperCase() + s.slice(1);
function render() {
  const ref = view === 'week' ? C.add(week, 3) : view === 'day' ? dayRef : monthRef;
  const cal = S.cals.find(c => c.id === S.active);
  $('#head').replaceChildren(
    el('h1', {}, cap(MES[+ref.slice(5, 7) - 1]), el('small', {}, ref.slice(0, 4) + ' · ' + cal.name)),
    ib('left', 'Anterior', () => go(-1)),
    el('button', { class: 'ic', 'aria-label': 'Ir a hoy', onclick: goToday }, el('b', {}, 'Hoy')),
    ib('right', 'Siguiente', () => go(1)),
    ib('menu', 'Menú', menu),
    el('nav', { class: 'tabs' }, [['day', 'Día', 'Vista diaria'], ['week', 'Semana', 'Vista semanal'], ['month', 'Mes', 'Vista mensual']].map(([v, n, l]) =>
      el('button', { class: view === v ? 'on' : '', 'aria-label': l, 'aria-pressed': String(view === v), onclick: () => setView(v) }, n))));
  keepTyping(() => $('#main').replaceChildren(...(view === 'week' ? weekView() : view === 'day' ? dayView() : [monthView()])));
}
// La pestaña elegida se recuerda; tocar un dia en la semana o el mes solo lo abre de paso.
function setView(v) {
  if (v === view) return;
  if (v === 'day') { if (view === 'month') dayRef = monthRef.slice(0, 7) === today.slice(0, 7) ? today : monthRef.slice(0, 8) + '01'; else dayRef = week === C.weekStart(today) ? today : week; week = C.weekStart(dayRef); }
  if (v === 'week' && view === 'month' && monthRef.slice(0, 7) !== C.add(week, 3).slice(0, 7)) week = C.weekStart(monthRef.slice(0, 8) + '01');
  if (v === 'month') monthRef = view === 'day' ? dayRef : C.add(week, 3);
  view = v; S.settings.view = v; save(); render(); scrollTo(0, 0); if (v === 'week' && week === C.weekStart(today)) scrollDay(today);
}
function openDay(d) { view = 'day'; dayRef = d; week = C.weekStart(d); render(); scrollTo(0, 0); }
function dayView() {
  const strip = []; for (let i = 0; i < 7; i++) {
    const d = C.add(week, i), n = C.forDay(S.tasks, S.active, d).filter(t => !C.isDone(t, d, t.rep)).length;
    strip.push(el('button', { class: (d === dayRef ? 'on' : '') + (d === today ? ' now' : ''), 'data-drop': d, 'aria-label': 'Ver ' + DIA[i] + ' ' + (+d.slice(8)), onclick: () => openDay(d) }, el('small', {}, DIA[i]), el('b', {}, +d.slice(8)), el('i', { class: n ? 'has' : '' })));
  }
  return [el('div', { class: 'strip' }, strip), daySec(dayRef, 12)];
}
function go(n) { if (view === 'week') week = C.add(week, 7 * n); else if (view === 'day') { dayRef = C.add(dayRef, n); week = C.weekStart(dayRef); } else monthRef = C.addMonths(monthRef.slice(0, 8) + '01', n); render(); scrollTo(0, 0); }
function goToday() { week = C.weekStart(today); monthRef = dayRef = today; render(); scrollDay(today); }
function scrollDay(d) { if (view !== 'week') return scrollTo(0, 0); const e = document.querySelector('[data-d="' + d + '"]'); if (e) scrollTo(0, e.offsetTop - $('#head').offsetHeight - 6); }
function weekView() {
  const days = []; for (let i = 0; i < 7; i++) days.push(daySec(C.add(week, i), i > 4 ? 3 : 5));
  return [el('div', { class: 'week' }, days), daySec(null, 6)];
}
function daySec(d, lines) {
  const list = C.forDay(S.tasks, S.active, d);
  const inp = el('input', { class: 'new', enterKeyHint: 'enter', maxLength: 500, 'aria-label': 'Nueva tarea ' + (d || 'algún día'), autocomplete: 'off' });
  const addIt = () => {
    const v = inp.value.trim(); if (inp.dead || !v) return; inp.value = '';
    S.tasks.push(newTask(v, d)); commit(); reveal();
  };
  inp.addEventListener('beforeinput', e => { if (e.inputType === 'insertLineBreak') { e.preventDefault(); addIt(); } }); // algunos teclados no envian la tecla Intro
  inp.flush = addIt; inp.cal = S.active;
  inp.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); addIt(); } });
  inp.addEventListener('blur', () => { if (!inp.dead && inp.value.trim()) setTimeout(addIt, 120); }); // deja terminar el toque que quito el foco
  const blanks = Math.max(0, lines - list.length - 1);
  return el('section', { class: 'day' + (d === today ? ' today' : d && d < today ? ' past' : ''), 'data-d': d || '' },
    el(d && view === 'week' ? 'button' : 'div', { class: 'dh', onclick: d && view === 'week' ? () => openDay(d) : null, 'aria-label': d && view === 'week' ? 'Abrir ' + DIA[C.dow(d)] + ' ' + (+d.slice(8)) : null }, d ? el('span', {}, +d.slice(8) + ' ' + MES[+d.slice(5, 7) - 1].slice(0, 3)) : el('span', {}, 'Algún día'), el('span', {}, d ? DIA[C.dow(d)] : '')),
    list.map(t => taskRow(t, d)),
    el('div', { class: 'row' }, inp),
    Array.from({ length: blanks }, () => el('div', { class: 'row', onclick: () => inp.focus({ preventScroll: true }) })));
}
function taskRow(t, d) {
  const done = C.isDone(t, d, t.rep), sub = t.subs.length ? t.subs.filter(s => C.isDone(s, d, t.rep)).length + '/' + t.subs.length : null;
  const row = el('div', { class: 'row task' + (done ? ' done on' : ''), 'data-id': t.id },
    el('button', { class: 'tt', onclick: () => taskSheet(t.id, d) }, t.color ? el('span', { class: 'hl', style: 'background:' + t.color }, t.title) : t.title),
    el('span', { class: 'meta' }, t.time && el('span', {}, t.time), sub && el('span', {}, sub), t.notes && icon('note'), t.files.length > 0 && icon('clip'), t.rep && icon('rep'), t.remind != null && icon('bell')),
    el('button', { class: 'ck', 'aria-label': (done ? 'Desmarcar ' : 'Completar ') + t.title, onclick: () => { C.setDone(t, d, t.rep, !done); commit(); } }, el('i')));
  row.addEventListener('contextmenu', e => e.preventDefault());
  row.addEventListener('touchstart', e => startPress(e, t, d, row), { passive: true });
  return row;
}
function monthView() {
  const first = monthRef.slice(0, 8) + '01', start = C.weekStart(first), cells = DIA.map(x => el('b', {}, x));
  for (let i = 0; i < 42; i++) {
    const d = C.add(start, i); if (i === 35 && d.slice(0, 7) !== first.slice(0, 7)) break;
    const l = C.forDay(S.tasks, S.active, d);
    cells.push(el('button', { class: 'cell' + (d.slice(0, 7) !== first.slice(0, 7) ? ' out' : '') + (d === today ? ' now' : ''), 'aria-label': +d.slice(8) + ' de ' + MES[+d.slice(5, 7) - 1] + ', ' + l.length + ' tareas', onclick: () => openDay(d) },
      el('em', {}, +d.slice(8)), l.slice(0, 3).map(t => el('span', { class: C.isDone(t, d, t.rep) ? 'd' : '', style: t.color ? 'color:#111;background:' + t.color : null }, t.title)), l.length > 3 && el('small', {}, '+' + (l.length - 3))));
  }
  return el('div', { class: 'month' }, cells);
}

/* ---------- Mover y arrastrar ---------- */
function dropEmpty(t) { if (!C.hasDays(t)) S.tasks = S.tasks.filter(x => x !== t); }
function moveTask(t, from, to, beforeId) {
  let m = t;
  if (t.rep && to !== from) { // mover una repeticion la separa de la serie
    m = JSON.parse(JSON.stringify(t));
    Object.assign(m, { id: C.uid(), uid: null, rep: null, skip: [], done: C.isDone(t, from, t.rep), doneDates: [], date: to });
    m.subs.forEach(s => { s.done = C.isDone(s, from, true); s.doneDates = []; });
    t.skip.push(from); S.tasks.push(m); dropEmpty(t);
  } else if (!t.rep) m.date = to;
  if (!m.date) { m.time = null; m.remind = null; }
  const list = C.forDay(S.tasks, m.cal, to).filter(x => x !== m);
  const i = beforeId ? list.findIndex(x => x.id === beforeId) : -1;
  const next = i < 0 ? null : list[i], prev = i < 0 ? list[list.length - 1] : list[i - 1];
  m.order = next ? (prev ? (prev.order + next.order) / 2 : next.order - 1) : prev ? prev.order + 1 : m.order;
  return m;
}
let drag = null;
function startPress(e, t, d, row) {
  if (e.touches.length > 1) return cancelDrag();
  const p = e.touches[0];
  drag = { t, d, row, x: p.clientX, y: p.clientY, on: false };
  drag.timer = setTimeout(() => {
    if (!drag) return;
    drag.on = true; row.classList.add('drag'); if (navigator.vibrate) navigator.vibrate(20);
    drag.ghost = el('div', { id: 'ghost' }, t.title); document.body.append(drag.ghost); hover(drag.x, drag.y);
    drag.scroll = setInterval(() => { const v = drag.y < 110 ? -9 : drag.y > innerHeight - 90 ? 9 : 0; if (v) { scrollBy(0, v); hover(drag.x, drag.y); } }, 16);
  }, 420);
}
function hover(x, y) {
  drag.x = x; drag.y = y; drag.ghost.style.left = Math.min(innerWidth - drag.ghost.offsetWidth / 2 - 8, Math.max(drag.ghost.offsetWidth / 2 + 8, x)) + 'px'; drag.ghost.style.top = y + 'px';
  document.querySelectorAll('.drop,.dropday').forEach(e => e.classList.remove('drop', 'dropday'));
  const at = document.elementFromPoint(x, y), sec = at && at.closest('.day,[data-drop]'), r = at && at.closest('.task');
  drag.to = sec; drag.before = r ? r.dataset.id : null;
  if (sec) sec.classList.add('dropday'); if (r) r.classList.add('drop');
}
function cancelDrag() {
  if (!drag) return; clearTimeout(drag.timer); clearInterval(drag.scroll);
  if (drag.ghost) drag.ghost.remove(); drag.row.classList.remove('drag');
  document.querySelectorAll('.drop,.dropday').forEach(e => e.classList.remove('drop', 'dropday')); drag = null;
}
document.addEventListener('touchmove', e => {
  if (!drag) return; const p = e.touches[0];
  if (drag.on) { e.preventDefault(); hover(p.clientX, p.clientY); }
  else if (Math.hypot(p.clientX - drag.x, p.clientY - drag.y) > 9) cancelDrag();
}, { passive: false });
document.addEventListener('touchend', e => {
  if (!drag) return; const g = drag; cancelDrag(); if (!g.on) return;
  e.preventDefault();
  if (g.to && g.before !== g.t.id) { const to = g.to.dataset.drop || g.to.dataset.d || null; if (g.to.dataset.drop && to === g.d) return; undoable('Tarea movida', () => moveTask(g.t, g.d, to, g.before)); }
}, { passive: false });
document.addEventListener('touchcancel', cancelDrag);
let sx = null, sy;
$('#main').addEventListener('touchstart', e => { sx = e.touches.length === 1 ? e.touches[0].clientX : null; sy = e.touches[0].clientY; }, { passive: true });
$('#main').addEventListener('touchmove', () => { if (drag && drag.on) sx = null; }, { passive: true });
$('#main').addEventListener('touchend', e => {
  if (sx === null) return; const p = e.changedTouches[0], dx = p.clientX - sx, dy = p.clientY - sy; sx = null;
  if (Math.abs(dx) > 80 && Math.abs(dy) < 45) go(dx < 0 ? 1 : -1);
});

/* ---------- Paneles ---------- */
let onClose = null;
function sheet(build, closing) {
  onClose = closing || null; const s = $('#sheet');
  const draw = () => { const old = s.querySelector('.panel'), top = old ? old.scrollTop : 0;
    const f = document.activeElement, txt = old && old.contains(f) && (f.tagName === 'TEXTAREA' || (f.tagName === 'INPUT' && ['text', 'search'].includes(f.type)));
    const name = e => e.getAttribute('aria-label') || e.placeholder, same = () => [...s.querySelectorAll('input,textarea')].filter(e => name(e) === name(f));
    const i = txt ? same().indexOf(f) : -1, at = txt ? f.selectionStart : 0, v = txt ? f.value : '';
    s.replaceChildren(el('div', { class: 'panel', role: 'dialog', 'aria-modal': 'true' }, build(draw))); s.querySelectorAll('textarea').forEach(grow); s.firstChild.scrollTop = top;
    const n = i >= 0 && same()[i]; if (n) { n.value = v; n.focus({ preventScroll: true }); n.setSelectionRange(at, at); }
  };
  s.replaceChildren(); s.hidden = false; document.body.style.overflow = 'hidden'; draw();
}
function closeSheet() {
  const s = $('#sheet'); if (s.hidden) return false;
  if (document.activeElement) document.activeElement.blur();
  s.hidden = true; s.replaceChildren(); document.body.style.overflow = '';
  const f = onClose; onClose = null; if (f) f(); render(); return true;
}
$('#sheet').addEventListener('click', e => { if (e.target.id === 'sheet') closeSheet(); });
// Lo llama Android al pulsar Atras. Devuelve false si la app debe salir.
window.onBack = () => { if (closeSheet()) return true; if (view !== S.settings.view) { view = S.settings.view; render(); scrollTo(0, 0); return true; } return false; };

function taskSheet(id, d) {
  const t = S.tasks.find(x => x.id === id); if (!t) return;
  let cur = t, day = d;
  sheet(draw => {
    const t = cur, up = () => { save(); draw(); }, done = C.isDone(t, day, t.rep);
    const title = el('textarea', { rows: 1, value: t.title, maxLength: 500, 'aria-label': 'Título', oninput: e => { grow(e.target); if (e.target.value.trim()) { t.title = e.target.value.trim().replace(/\n/g, ' '); save(); } } });
    title.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); title.blur(); } });
    const move = to => { cur = moveTask(t, day, to); day = to; up(); };
    const chip = (txt, on, fn) => el('button', { class: 'chip' + (on ? ' on' : ''), 'aria-pressed': String(!!on), onclick: fn }, txt);
    const setRep = (r, wait) => {
      if (!r) { t.done = done; t.subs.forEach(s => { s.done = C.isDone(s, day, !!t.rep); s.doneDates = []; }); t.rep = null; t.doneDates = []; t.skip = []; t.date = day; }
      else {
        const was = !!t.rep;
        t.rep = r;
        if (!was) { t.doneDates = t.done ? [day] : []; t.done = false; t.subs.forEach(s => { s.doneDates = s.done ? [day] : []; s.done = false; }); C.alignStart(t); day = t.date; }
        else { C.alignStart(t); if (!C.occurs(t, day)) day = t.date; }
      }
      if (!wait) return up();
      // Redibujar ahora anularia el toque que ha quitado el foco al campo.
      const s = $('#sheet'), panel = s.firstChild; save(); setTimeout(() => { if (!s.hidden && s.firstChild === panel) draw(); }, 200);
    };
    const r = t.rep;
    const late = () => { if (t.remind != null && !t.rep && day && !C.reminders([t], new Date()).length && !t.done) toast('Esa hora ya ha pasado: no habrá aviso'); };
    const subIn = el('input', { class: 'f', placeholder: 'Añadir subtarea', enterKeyHint: 'enter', maxLength: 300 });
    const addSub = () => { const v = subIn.value.trim(); if (!v) return false; subIn.value = ''; t.subs.push({ id: C.uid(), t: v, done: false, doneDates: [] }); save(); return true; };
    subIn.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); if (addSub()) { draw(); $('#sheet input[placeholder="Añadir subtarea"]').focus(); reveal(); } } });
    subIn.addEventListener('blur', () => { if (subIn.isConnected && addSub()) setTimeout(() => { if (!$('#sheet').hidden) draw(); }, 120); });
    return [
      el('div', { class: 'top' + (done ? ' on' : '') }, title, el('button', { class: 'ck', 'aria-label': 'Completada', onclick: () => { C.setDone(t, day, t.rep, !done); up(); } }, el('i'))),
      r && el('p', { class: 'hint' }, 'Tarea repetida: el título y los detalles cambian en toda la serie. Al cambiar la fecha se mueve solo este día.'),
      el('h3', {}, 'Fecha'),
      el('input', { class: 'f', type: 'date', value: day || '', 'aria-label': 'Fecha', onchange: e => { if (C.isDate(e.target.value) && e.target.value !== day) move(e.target.value); else draw(); } }),
      el('div', { class: 'chips', style: 'margin-top:10px' }, chip('Hoy', day === today, () => day !== today && move(today)), chip('Mañana', day === C.add(today, 1), () => day !== C.add(today, 1) && move(C.add(today, 1))), day && chip('+1 semana', false, () => move(C.add(day, 7))), chip('Algún día', !day, () => day && move(null))),
      day && el('div', { class: 'two' },
        el('div', {}, el('h3', {}, 'Hora'), el('input', { class: 'f', type: 'time', value: t.time || '', 'aria-label': 'Hora', onchange: e => { t.time = e.target.value.slice(0, 5) || null; if (!t.time) t.remind = null; up(); late(); } })),
        el('div', {}, el('h3', {}, 'Recordatorio'), el('select', { class: 'f', 'aria-label': 'Recordatorio', onchange: e => { const v = e.target.value; t.remind = v === '' ? null : +v; if (v !== '' && !t.time) t.time = '09:00'; if (v !== '' && N) N.requestNotifications(); up(); late(); } },
          [['', 'Ninguno'], [0, 'A la hora'], [5, '5 min antes'], [15, '15 min antes'], [30, '30 min antes'], [60, '1 hora antes'], [1440, '1 día antes']].concat(t.remind != null && ![0, 5, 15, 30, 60, 1440].includes(t.remind) ? [[t.remind, t.remind + ' min antes']] : []).map(o => el('option', { value: String(o[0]), selected: String(t.remind ?? '') === String(o[0]) }, o[1]))))),
      day && [el('h3', {}, 'Repetir'),
        el('div', { class: 'chips' }, [[null, 'Nunca'], ['day', 'Día'], ['week', 'Semana'], ['month', 'Mes'], ['year', 'Año']].map(([f, n]) => chip(n, f ? r && r.freq === f : !r, () => { if (f ? !r || r.freq !== f : r) setRep(f && { freq: f, n: 1, days: f === 'week' ? [C.dow(day)] : [], until: r ? r.until : null }); }))),
        r && el('div', { class: 'two' },
          el('div', {}, el('h3', {}, 'Cada cuántos'), el('input', { class: 'f', type: 'number', min: 1, max: 999, value: r.n, 'aria-label': 'Intervalo', onchange: e => setRep({ ...r, n: Math.min(999, Math.max(1, Math.floor(+e.target.value) || 1)) }, true) })),
          el('div', {}, el('h3', {}, 'Hasta'), el('input', { class: 'f', type: 'date', min: t.date, value: r.until || '', 'aria-label': 'Repetir hasta', onchange: e => { const v = e.target.value; setRep({ ...r, until: C.isDate(v) ? (v < t.date ? t.date : v) : null }); } }))),
        r && r.freq === 'week' && el('div', { class: 'chips', style: 'margin-top:12px' }, DIA.map((n, i) => chip(n, r.days.includes(i), () => { const l = r.days.includes(i) ? r.days.filter(x => x !== i) : [...r.days, i]; if (l.length) setRep({ ...r, days: l }); })))],
      el('h3', {}, 'Color'),
      el('div', { class: 'chips' }, el('button', { class: 'sw' + (!t.color ? ' on' : ''), 'aria-label': 'Sin color', onclick: () => { t.color = null; up(); } }, '×'), COLORS.map(c => swatch(c, t.color === c, () => { t.color = c; up(); })), custom(t.color && !COLORS.includes(t.color) ? t.color : null, v => { t.color = v; up(); })),
      el('h3', {}, 'Subtareas'),
      t.subs.map(s => { const on = C.isDone(s, day, t.rep); return el('div', { class: 'li' }, el('button', { class: 'ck' + (on ? ' on' : ''), 'aria-label': 'Completar ' + s.t, onclick: () => { C.setDone(s, day, t.rep, !on); up(); } }, el('i')), el('input', { class: 'g', value: s.t, maxLength: 300, 'aria-label': 'Subtarea', oninput: e => { if (e.target.value.trim()) { s.t = e.target.value.trim(); save(); } } }), ib('x', 'Borrar subtarea ' + s.t, () => { t.subs = t.subs.filter(x => x !== s); up(); })); }), subIn,
      el('h3', {}, 'Notas'), el('textarea', { class: 'f', rows: 3, value: t.notes, 'aria-label': 'Notas', oninput: e => { grow(e.target); t.notes = e.target.value; save(); } }),
      el('h3', {}, 'Adjuntos'),
      t.files.map(f => { const im = /^image\//.test(f.type) && el('img', { alt: '' }); if (im) getFile(f.id).then(b => { if (b) { const u = URL.createObjectURL(b); im.onload = () => URL.revokeObjectURL(u); im.src = u; } }).catch(() => {}); return el('div', { class: 'li' }, im, el('button', { class: 'g', onclick: () => openFile(f, () => taskSheet(t.id, day)) }, f.name), ib('x', 'Quitar ' + f.name, () => { t.files = t.files.filter(x => x !== f); up(); })); }),
      el('button', { class: 'chip', style: 'margin-top:10px', onclick: () => pick('', async b => { if (b.size > MAXFILE) return toast('El archivo supera los 10 MB'); try { const f = { id: C.uid(), name: b.name, type: b.type, size: b.size }; await files('readwrite', s => s.put(b, f.id)); t.files.push(f); up(); } catch (e) { toast('No se ha podido guardar el adjunto'); } }) }, 'Añadir archivo'),
      S.cals.length > 1 && [el('h3', {}, 'Calendario'), el('select', { class: 'f', 'aria-label': 'Calendario', onchange: e => { t.cal = e.target.value; save(); } }, S.cals.map(c => el('option', { value: c.id, selected: c.id === t.cal }, c.name)))],
      el('div', { class: 'chips', style: 'margin-top:24px' },
        el('button', { class: 'chip', onclick: () => { closeSheet(); undoable('Tarea duplicada', () => {
          const c = JSON.parse(JSON.stringify(t)); Object.assign(c, { id: C.uid(), uid: null, done: false, doneDates: [], order: newTask('', null).order }); c.subs.forEach(s => Object.assign(s, { id: C.uid(), done: false, doneDates: [] })); S.tasks.push(c); }); } }, 'Duplicar'),
        r && el('button', { class: 'chip red', onclick: () => { closeSheet(); undoable('Día eliminado', () => { t.skip.push(day); dropEmpty(t); }); } }, 'Eliminar este día'),
        el('button', { class: 'chip red', onclick: () => { closeSheet(); undoable('Tarea eliminada', () => { S.tasks = S.tasks.filter(x => x.id !== t.id); }); } }, r ? 'Eliminar la serie' : 'Eliminar')),
      el('button', { class: 'btn', onclick: closeSheet }, 'Listo')];
  });
}
const swatch = (c, on, fn) => el('button', { class: 'sw' + (on ? ' on' : ''), style: 'background:' + c, 'aria-label': 'Color ' + c, onclick: fn });
const custom = (v, fn) => el('label', { class: 'sw' + (v ? ' on' : ''), style: v ? 'background:' + v : '' }, v ? '' : '+', el('input', { type: 'color', value: v || '#ffcc88', 'aria-label': 'Color personalizado', onchange: e => fn(e.target.value) }));
async function openFile(f, back) {
  const b = await getFile(f.id).catch(() => null); if (!b) return toast('No se encuentra el adjunto');
  if (!/^image\//.test(f.type)) return saveOut(f.name, b);
  const u = URL.createObjectURL(b);
  sheet(() => [el('h2', {}, f.name), el('img', { class: 'big', src: u, alt: f.name }), el('button', { class: 'btn', onclick: () => saveOut(f.name, b) }, 'Guardar en el móvil'), el('button', { class: 'chip', style: 'margin-top:12px', onclick: () => { URL.revokeObjectURL(u); back(); } }, 'Volver')], () => URL.revokeObjectURL(u));
}

function menu() {
  sheet(draw => {
    const g = S.settings, item = (n, fn) => el('div', { class: 'li' }, el('button', { class: 'g', onclick: fn }, n));
    const inp = el('input', { class: 'f', placeholder: 'Nuevo calendario', enterKeyHint: 'enter', maxLength: 60 });
    const addCal = () => { const v = inp.value.trim(); if (!v) return; const c = { id: C.uid(), name: v }; S.cals.push(c); S.active = c.id; save(); draw(); };
    inp.addEventListener('keydown', e => { if (e.key === 'Enter') addCal(); });
    return [el('h2', {}, 'Schedule Zaza'),
      item('Buscar tareas', searchSheet),
      el('h3', {}, 'Calendarios'),
      S.cals.map(c => el('div', { class: 'li' + (c.id === S.active ? ' on' : '') }, el('button', { class: 'g', onclick: () => { S.active = c.id; save(); closeSheet(); } }, c.name), el('button', { class: 'hint', onclick: () => calSheet(c) }, 'Editar'))),
      el('div', { class: 'li' }, inp, el('button', { class: 'chip', onclick: addCal }, 'Crear')),
      el('h3', {}, 'Tareas pendientes'),
      item('Pasar pendientes a hoy', () => { const l = C.overdue(S.tasks, today).filter(t => t.cal === S.active); closeSheet(); if (!l.length) return toast('No hay tareas pendientes de días anteriores'); undoable(l.length + (l.length === 1 ? ' tarea pasada a hoy' : ' tareas pasadas a hoy'), () => rollOver(l)); goToday(); }),
      item('Hacerlo cada día: ' + (g.roll ? 'activado' : 'desactivado'), () => { g.roll = !g.roll; save(); if (g.roll) autoRoll(); draw(); }),
      N && [el('h3', {}, 'Avisos'), !N.notificationsEnabled() && el('p', { class: 'hint red' }, 'Las notificaciones están bloqueadas: no recibirás recordatorios.'),
        item('Enviar aviso de prueba', () => { if (N.notificationsEnabled()) N.testNotification(); else N.requestNotifications(); }), item('Ajustes de notificaciones', () => N.openSettings('notifications')), item('Ajustes de batería de la app', () => N.openSettings('app'))],
      N && [el('h3', {}, 'Widget'), item('Añadir widget a la pantalla de inicio', () => { closeSheet(); if (!N.addWidget()) widgetHelp(); }), item('No aparece: cómo añadirlo a mano', widgetHelp)],
      el('h3', {}, 'Tema'), el('div', { class: 'chips' }, Object.keys(THEMES).map(k => el('button', { class: 'chip' + (g.theme === k ? ' on' : ''), onclick: () => { g.theme = k; save(); applyTheme(); draw(); } }, THEMES[k][0]))),
      el('h3', {}, 'Color principal'), el('div', { class: 'chips' }, ACCENTS.map(c => swatch(c, g.accent === c, () => { g.accent = c; save(); applyTheme(); draw(); })), custom(g.accent && !ACCENTS.includes(g.accent) ? g.accent : null, v => { g.accent = v; save(); applyTheme(); draw(); })),
      el('h3', {}, 'Compartir y sincronizar'),
      item('Compartir esta semana', shareWeek),
      item('Imprimir o guardar en PDF', () => { closeSheet(); setTimeout(() => N ? N.print() : window.print(), 200); }),
      item('Exportar calendario (.ics)', () => saveOut('schedule-zaza.ics', new Blob([C.toICS(S.tasks.filter(t => t.cal === S.active))], { type: 'text/calendar' }))),
      item('Importar calendario (.ics)', () => pick('.ics,text/calendar', importIcs)),
      el('h3', {}, 'Copia de seguridad'),
      item('Guardar copia', backup), item('Restaurar copia', () => pick('.json,application/json', restore)),
      el('p', { class: 'hint' }, 'Los datos están solo en este móvil. Si desinstalas la app se borran: guarda una copia antes.'),
      el('button', { class: 'btn', onclick: closeSheet }, 'Listo')];
  });
}
function widgetHelp() {
  sheet(() => [el('h2', {}, 'Añadir el widget a mano'),
    el('ol', { class: 'steps' }, ['Mantén pulsado un hueco vacío de la pantalla de inicio.', 'Toca Widgets.', 'Busca Schedule Zaza y arrastra Hoy a la pantalla.', 'Para cambiar su tamaño, mantenlo pulsado y tira de los bordes.'].map(x => el('li', {}, x))),
    el('p', { class: 'hint' }, 'En Xiaomi, Redmi y POCO, para añadirlo desde la app hay que permitir antes Accesos directos en la pantalla de inicio, en los permisos de la app.'),
    el('button', { class: 'chip', onclick: () => N.openSettings('app') }, 'Abrir permisos de la app'),
    el('button', { class: 'btn', onclick: closeSheet }, 'Listo')]);
}
function calSheet(c) {
  const n = S.tasks.filter(t => t.cal === c.id).length;
  sheet(() => [el('h2', {}, 'Editar calendario'), el('input', { class: 'f', value: c.name, maxLength: 60, 'aria-label': 'Nombre', oninput: e => { if (e.target.value.trim()) { c.name = e.target.value.trim(); save(); } } }),
    S.cals.length > 1 && el('button', { class: 'chip red', style: 'margin-top:20px', onclick: () => { closeSheet(); undoable('Calendario eliminado', () => { S.cals = S.cals.filter(x => x.id !== c.id); S.tasks = S.tasks.filter(t => t.cal !== c.id); if (S.active === c.id) S.active = S.cals[0].id; }); } }, 'Eliminar con sus ' + n + ' tareas'),
    el('button', { class: 'btn', onclick: () => menu() }, 'Listo')]);
}
function searchSheet() {
  sheet(() => {
    const res = el('div'), q = el('input', { class: 'f', placeholder: 'Buscar tareas', enterKeyHint: 'search', oninput: () => {
      const l = C.search(S.tasks, q.value);
      res.replaceChildren(...(l.length ? l.slice(0, 100).map(t => { const d = C.nextDate(t, today); return el('div', { class: 'li' }, el('button', { class: 'g', onclick: () => { closeSheet(); openTask(t.id, d); } }, t.title, el('div', { class: 'hint', style: 'margin:0' }, (d ? d.split('-').reverse().join('/') : 'Algún día') + ' · ' + S.cals.find(c => c.id === t.cal).name))); }) : q.value.trim() ? [el('p', { class: 'hint' }, 'Sin resultados')] : []));
    } });
    setTimeout(() => q.focus(), 50);
    return [el('h2', {}, 'Buscar'), q, res, el('button', { class: 'btn', onclick: closeSheet }, 'Cerrar')];
  });
}
// La usan la busqueda y Android al tocar una notificacion.
window.openTask = (id, d) => {
  const t = S.tasks.find(x => x.id === id); closeSheet(); if (!t) return goToday();
  S.active = t.cal; save();
  if (C.isDate(d)) return openDay(d);
  view = 'week'; render(); scrollDay('');
};
function rollOver(l) { l.forEach(t => { moveTask(t, t.date, today); }); }
function autoRoll() { const l = S.settings.roll ? C.overdue(S.tasks, today) : []; if (l.length) { rollOver(l); save(); } }
window.onNotifications = ok => { if (!ok) toast('Sin permiso de notificaciones no habrá avisos', 'Ajustes', () => N.openSettings('notifications')); };
function shareWeek() {
  let s = 'Semana del ' + week.split('-').reverse().join('/') + '\n';
  for (let i = 0; i < 7; i++) { const d = C.add(week, i), l = C.forDay(S.tasks, S.active, d); if (l.length) s += '\n' + DIA[i] + ' ' + (+d.slice(8)) + '\n' + l.map(t => (C.isDone(t, d, t.rep) ? '✓ ' : '- ') + (t.time ? t.time + ' ' : '') + t.title).join('\n') + '\n'; }
  if (N) N.share(s); else if (navigator.share) navigator.share({ text: s }).catch(() => {}); else toast('Compartir solo funciona en el móvil');
}
async function importIcs(f) {
  try {
    const r = C.fromICS(await f.text()); if (!r.tasks.length) return toast('El archivo no contiene eventos');
    const have = new Set(S.tasks.filter(t => t.cal === S.active).flatMap(t => [t.uid, t.id + '@schedule-zaza']));
    const add = r.tasks.filter(t => !t.uid || !have.has(t.uid));
    closeSheet();
    undoable(add.length + (add.length === 1 ? ' tarea importada' : ' tareas importadas') + (r.tasks.length - add.length ? ', ' + (r.tasks.length - add.length) + ' ya estaban' : '') + (r.simplified ? '. ' + r.simplified + ' con repetición no compatible, importadas una sola vez' : ''), () => add.forEach(t => { S.tasks.push(Object.assign(newTask(t.title, t.date), t)); }));
    if (N && add.some(t => t.remind != null)) N.requestNotifications();
  } catch (e) { toast('No se ha podido leer el archivo .ics'); }
}
async function backup() {
  try {
    const out = { ...S, blobs: {} };
    for (const t of S.tasks) for (const f of t.files) { const b = await getFile(f.id); if (b) out.blobs[f.id] = await dataUrl(b); }
    await saveOut('schedule-zaza-' + today + '.json', new Blob([JSON.stringify(out)], { type: 'application/json' }));
  } catch (e) { toast('No se ha podido crear la copia'); }
}
async function restore(f) {
  let n, blobs;
  try {
    const raw = JSON.parse(await f.text()); n = C.cleanState(raw);
    blobs = Object.entries(raw.blobs || {}).map(([k, v]) => [k, fromDataUrl(v)]);
  } catch (e) { return toast('Ese archivo no es una copia válida'); }
  sheet(() => [el('h2', {}, 'Restaurar copia'), el('p', {}, 'La copia tiene ' + n.tasks.length + ' tareas y sustituirá a las ' + S.tasks.length + ' actuales.'),
    el('button', { class: 'btn', onclick: async () => {
      try { await files('readwrite', s => { blobs.forEach(([k, b]) => s.put(b, k)); }); } catch (e) { return toast('No hay espacio para los adjuntos'); }
      closeSheet(); undoable('Copia restaurada', () => { S = n; }); applyTheme(); } }, 'Sustituir'),
    el('button', { class: 'chip', style: 'margin-top:12px', onclick: closeSheet }, 'Cancelar')]);
}

function tick() { const t = C.localYmd(new Date()); if (t !== today) { const cur = week === C.weekStart(today); if (dayRef === today) dayRef = t; today = t; if (cur) week = C.weekStart(view === 'day' ? dayRef : t); autoRoll(); syncReminders(); if ($('#sheet').hidden) render(); } }
document.addEventListener('visibilitychange', () => {
  if (!document.hidden) tick();
  else { const f = document.activeElement; if (f && f.flush) f.flush(); else if (f && f.closest('#sheet')) f.blur(); } // Android puede cerrar la app sin avisar
  syncReminders();
});
setInterval(tick, 30000);
applyTheme(); autoRoll(); render(); scrollDay(today); syncReminders(); cleanFiles().catch(() => {});
if (broken) toast(broken, 'Entendido', () => {});

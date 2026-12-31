'use strict';
const KEY = new URLSearchParams(location.search).get('t') || '';
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => '&#' + c.charCodeAt(0) + ';');
const COL = ['#3de0a0', '#22d3ee', '#a855f7', '#f59e0b', '#ec4899', '#3b82f6'];
const OUTC = '#3de0a0';
let B, C, D = {ins: [], outs: [], apps: []}, rev = 0, tab = 'mix', vStrip = 0, vCat = 'Todas', vFind = '', drag = 0, dlg = null, seenNotice = -1, lost = 0, recOn = false, allBus = false;

async function api(path, body) {
  const r = await fetch('/api/' + path, {method: body ? 'POST' : 'GET', headers: {'X-Zaza': KEY}, body: body && JSON.stringify(body)});
  const j = await r.json();
  if (!r.ok) throw new Error(j.error || 'Error');
  return j;
}
let tt;
function toast(m) { const t = $('#toast'); t.textContent = m; t.classList.add('on'); clearTimeout(tt); tt = setTimeout(() => t.classList.remove('on'), 4200); }
const fail = e => { toast(e.message); refresh(true); };

// ---- cambios: se aplican aquí al momento y se envían sin saturar; gana siempre el último ----
const queue = new Map(); let busy = false;
function set(path, value, redraw = true) {
  let o = C;
  path.slice(0, -1).forEach(k => o = String(k)[0] === '#' ? o.find(x => x.id === +k.slice(1)) : o[k]);
  o[path.at(-1)] = value;
  queue.set(JSON.stringify(path), {path, value});
  pump();
  if (redraw) render();
}
async function pump() {
  if (busy) return;
  busy = true;
  while (queue.size) {
    const [k, v] = queue.entries().next().value;
    queue.delete(k);
    try { await api('set', v); } catch (e) { fail(e); }
  }
  busy = false;
}
async function refresh(force) {
  const r = await api('config');
  if (queue.size || busy || (drag && !force)) return;
  rev = r.rev;
  if (JSON.stringify(r.c) !== JSON.stringify(C)) { C = r.c; render(); }
}
const act = a => api('action', {a}).then(() => refresh()).catch(fail);

// ---- textos ----
const dbt = v => v <= -60 ? '−∞' : (v > 0 ? '+' : '') + v.toFixed(1).replace('.', ',').replace('-', '−') + ' dB';
const num = (v, u) => (Math.abs(v) >= 100 ? Math.round(v) : +v.toFixed(1)).toString().replace('.', ',').replace('-', '−') + (u ? (u[0] === ':' ? u : ' ' + u) : '');
const appName = e => (D.apps.find(a => a.exe.toLowerCase() === e.toLowerCase()) || {}).title || e.replace(/\.exe$/i, '');
const devName = (l, id) => id === '-' ? 'Ninguno' : (l.find(d => d.id === id) || {name: 'Dispositivo desconectado'}).name;
function srcName(s) {
  return s.tipo === 'mic' ? devName(D.ins, s.device) : s.tipo === 'app' ? appName(s.exe) : s.tipo === 'pc' ? (s.except ? 'Todo menos ' + appName(s.except) : 'Todo el PC') : 'Elegir origen';
}
const busName = (b, k) => /^Bus \d$/.test(b.name) ? b.name : (k + 1) + ' ' + b.name;
// Solo se muestran los buses en uso, salvo que se pidan todos
const busOn = k => allBus || k < 2 || C.buses[k].rec || C.buses[k].device !== '-' || C.strips.some(s => s.buses[k]);
const stripC = i => COL[i % 6];

// ---- mezclador ----
const fader = (path, v, c) => `<input class="v" type="range" min="-60" max="12" step="0.5" value="${v}" data-g='${JSON.stringify(path)}' aria-label="Volumen" title="Doble clic: 0 dB" style="--c:${c}">`;
function strip(s, i) {
  const p = k => ['strips', '#' + s.id, k], mic = s.src.tipo === 'mic', app = s.src.tipo === 'app' && D.apps.find(a => a.exe.toLowerCase() === s.src.exe.toLowerCase());
  const outs = C.outs.map((o, k) => [o, k]).filter(([o]) => o.device !== '-');
  return `<div class="card" data-s="${s.id}" style="--c:${stripC(i)}">
  <input class="nm" type="text" maxlength="24" value="${esc(s.name)}" data-t='${JSON.stringify(p('name'))}' aria-label="Nombre del canal" ${B.remote ? 'readonly' : ''}>
  <button class="src" data-a="src" title="${esc(srcName(s.src))}" ${B.remote ? 'disabled' : ''}>${esc(srcName(s.src))}</button><div class="st"></div>
  <div class="fd"><div class="mt"><i></i></div>${fader(p('gain'), s.gain, stripC(i))}<div class="gr" title="Lo que reducen los efectos"><i></i></div></div><div class="db" title="${mic ? 'Volumen del micrófono' : 'Volumen al grabar'}">${dbt(s.gain)}</div>
  ${mic ? `<div class="lb">Te oyes en</div><div class="pl">${outs.map(([o, k]) => `<button data-a="out" data-k="${k}" aria-pressed="${s.outs[k]}" style="--b:${OUTC}" title="${esc(o.name)}">${esc(o.name)}</button>`).join('')}</div>`
    : `<label class="lb" title="No cambia lo que se graba"><span>Volumen que oyes</span><span class="wv">${app ? Math.round(app.vol * 100) + ' %' : ''}</span></label><input type="range" min="0.01" max="1" step="0.01" value="${app ? app.vol : 1}" ${app ? '' : 'disabled'} data-w="${esc(s.src.exe || '')}" aria-label="Volumen que oyes">`}
  <div class="lb">Se graba en</div><div class="pl">${C.buses.map((b, k) => `<button data-a="bus" data-k="${k}" aria-pressed="${s.buses[k]}" style="--b:${COL[k]}" title="${esc(b.name)}" ${busOn(k) ? '' : 'hidden'}>${esc(busName(b, k))}</button>`).join('')}</div>
  <div class="bt"><button class="mu" data-a="mute" aria-pressed="${s.mute}" title="Silenciar">M</button><button class="so" data-a="solo" aria-pressed="${s.solo}" title="Solo este canal">S</button><button data-a="fx" aria-pressed="${s.fx_on && s.chain.some(n => n.on)}" title="Efectos">FX</button><button data-a="voz" aria-pressed="${s.voice_on}" title="${esc(s.voice || 'Voces')}">Voz</button></div></div>`;
}
function port(o, k, bus) {
  const g = bus ? 'buses' : 'outs', c = bus ? COL[k] : OUTC;
  return `<div class="card sm" data-${bus ? 'b' : 'o'}="${k}" style="--c:${c}"><input class="nm" type="text" maxlength="24" value="${esc(o.name)}" data-t='${JSON.stringify([g, k, 'name'])}' aria-label="Nombre" ${B.remote ? 'readonly' : ''}>
  <button class="src" data-a="dev" title="${esc(devName(D.outs, o.device))}" ${B.remote ? 'disabled' : ''}>${bus && o.device === '-' ? 'Enviar a…' : esc(devName(D.outs, o.device))}</button><div class="st"></div>
  <div class="fd"><div class="mt"><i></i></div>${fader([g, k, 'gain'], o.gain, c)}</div><div class="db">${dbt(o.gain)}</div>
  <div class="bt" style="grid-template-columns:1fr ${bus ? '2fr' : ''}"><button class="mu" data-a="pmute" aria-pressed="${o.mute}" title="Silenciar">M</button>${bus ? `<button class="rb" data-a="prec" aria-pressed="${o.rec}" ${B.remote ? 'disabled' : ''} title="Incluir en la grabación">Grabar</button>` : ''}</div></div>`;
}
function mixView() {
  const free = C.outs.findIndex(o => o.device === '-'), outs = C.outs.map((o, k) => o.device !== '-' ? port(o, k, false) : '').join('');
  return `<div class="mix"><div><h2>Entradas</h2><div class="row">${C.strips.map(strip).join('')}${C.strips.length < 16 && !B.remote ? '<button class="empty" data-a="add">+ Canal</button>' : ''}</div></div>
  <div><h2>Salidas</h2><div class="row">${outs}${free >= 0 && !B.remote ? `<button class="empty" data-a="addout" data-k="${free}">+ Salida</button>` : ''}</div></div>
  <div><h2>Buses de grabación</h2><div class="row">${C.buses.map((b, k) => busOn(k) ? port(b, k, true) : '').join('')}<button class="empty" data-a="allbus">${allBus ? 'Ver menos' : 'Ver los 6'}</button></div></div></div>`;
}

// ---- voces ----
function voiceView() {
  const s = C.strips.find(s => s.id === vStrip) || C.strips.find(s => s.src.tipo === 'mic') || C.strips[0];
  if (!s) return '<p class="note">Añade antes un canal con tu micrófono.</p>';
  vStrip = s.id;
  const cats = ['Todas', ...new Set(B.voices.map(v => v.cat))], q = vFind.toLowerCase();
  const l = B.voices.filter(v => (vCat === 'Todas' || v.cat === vCat) && v.name.toLowerCase().includes(q));
  return `<div class="bar"><label class="lb" for="vs">Canal</label><select id="vs">${C.strips.map(x => `<option value="${x.id}" ${x.id === s.id ? 'selected' : ''}>${esc(x.name)}</option>`).join('')}</select>
  <input id="vf" type="text" placeholder="Buscar voz" aria-label="Buscar voz" value="${esc(vFind)}"><button data-a="voff" ${s.voice_on ? '' : 'disabled'}>Volver a mi voz</button></div>
  <div class="chips bar">${cats.map(c => `<button data-cat="${esc(c)}" aria-pressed="${c === vCat}">${esc(c)}</button>`).join('')}</div>
  <div class="gd">${l.map(v => `<button class="vx" data-v="${esc(v.name)}" aria-pressed="${s.voice_on && s.voice === v.name}"><b>${esc(v.name)}</b><small>${v.ms < 6 ? 'Al instante' : 'Retardo ' + Math.round(v.ms) + ' ms'}</small></button>`).join('') || '<p class="note">Ninguna voz se llama así.</p>'}</div>`;
}

// ---- ajustes ----
const ACTS = () => [['', 'Elegir acción'], ['rec', 'Grabar o parar'], ...C.strips.flatMap(s => [['mute:' + s.id, 'Silenciar ' + s.name], ['voice:' + s.id, 'Voz sí/no en ' + s.name], ['solo:' + s.id, 'Solo ' + s.name], ['fx:' + s.id, 'Efectos sí/no en ' + s.name]]), ...B.voices.flatMap(v => vStrip ? [['setvoice:' + vStrip + ':' + v.name, 'Voz: ' + v.name]] : [])];
const sel = (id, l, v) => `<select id="${id}">${l.map(([a, b]) => `<option value="${esc(a)}" ${a === v ? 'selected' : ''}>${esc(b)}</option>`).join('')}</select>`;
let profiles = [];
function setView() {
  const cable = D.outs.find(d => /cable input|vb-audio/i.test(d.name)), acts = ACTS();
  return `<div class="set">
  <section><h2>Perfiles</h2><div class="ln"><input id="pn" type="text" maxlength="40" placeholder="Nombre, por ejemplo Directos" aria-label="Nombre del perfil"><button class="ok" data-a="psave">Guardar el actual</button></div>
  ${profiles.map(p => `<div class="ln"><span style="flex:1">${esc(p)}</span><button data-a="pload" data-n="${esc(p)}">Cargar</button><button data-a="pdel" data-n="${esc(p)}">Borrar</button></div>`).join('')}</section>
  <section><h2>Audio</h2><div class="ln"><label for="lat">Retardo</label>${sel('lat', [['baja', 'Bajo: menos retardo, exige más al PC'], ['equilibrada', 'Equilibrado'], ['estable', 'Estable: si oyes cortes']], C.latency)}</div>
  <div class="ln"><label for="al">Alinear pistas</label><input id="al" type="checkbox" ${C.align ? 'checked' : ''}><span class="note">Compensa el retardo de los efectos para que voz y juego queden cuadrados al grabar.</span></div></section>
  <section><h2>Grabaciones</h2><div class="ln"><label for="rd">Carpeta</label><input id="rd" type="text" value="${esc(C.rec_dir)}" placeholder="Música\\Mixer Zaza"><button data-a="orec">Abrir carpeta</button></div>
  <p class="note">Cada bus marcado se guarda en su propio WAV, y además la mezcla. Lo que no esté en un bus no se graba.</p></section>
  ${D.duck ? '<section><h2>Llamadas</h2><p class="note" id="duck">Windows baja el juego y la música mientras hablas por Discord, y así se graban más flojos. Para evitarlo, elige «No hacer nada» en la pestaña Comunicaciones.</p><div><button data-a="ocalls">Abrir ese ajuste de Windows</button></div></section>' : ''}
  <section><h2>OBS y Discord</h2><p class="note">${cable ? `Tienes un cable virtual: <b>${esc(cable.name)}</b>. Pulsa «Enviar a…» en un bus y elígelo; en OBS o Discord aparecerá como el micrófono CABLE Output.` : 'Para enviar un bus a OBS o Discord como si fuera un micrófono hace falta un cable virtual. VB-CABLE es gratuito, y el mezclador lo reconoce al instalarlo.'}</p>${cable ? '' : '<div><button data-a="ocable">Abrir la web de VB-CABLE</button></div>'}</section>
  <section><h2>Atajos de teclado</h2>${C.hotkeys.map((h, i) => `<div class="ln"><button data-key="${i}" style="width:200px">${esc(h.keys) || 'Pulsa para elegir'}</button><select data-ha="${i}" aria-label="Acción">${acts.map(([a, b]) => `<option value="${esc(a)}" ${a === h.action ? 'selected' : ''}>${esc(b)}</option>`).join('')}</select><button data-a="hdel" data-i="${i}">Quitar</button></div>`).join('')}
  <div><button data-a="hadd" ${C.hotkeys.length >= 40 ? 'disabled' : ''}>Añadir atajo</button></div><p class="note">Funcionan aunque estés dentro del juego, y también desde un Stream Deck.</p></section>
  <section><h2>Control desde el móvil</h2><div class="ln"><label for="mo">Permitir</label><input id="mo" type="checkbox" ${C.remote ? 'checked' : ''}><span class="note">Solo en tu Wi-Fi de casa: la conexión no va cifrada. Windows preguntará si permites el acceso; elige Redes privadas.</span></div><div id="qr"></div></section>
  <section><h2>Aspecto</h2><div class="chips">${[['noche', 'Noche'], ['grafito', 'Grafito'], ['violeta', 'Violeta'], ['oceano', 'Océano'], ['ambar', 'Ámbar'], ['claro', 'Claro']].map(([k, n]) => `<button data-skin="${k}" aria-pressed="${C.skin === k}">${n}</button>`).join('')}</div></section>
  <section><h2>Diagnóstico</h2><div id="diag" class="note"></div><div><button data-a="olog">Abrir registro</button></div></section></div>`;
}

async function qr() {
  const q = $('#qr');
  if (!q || !C.remote) return;
  try { const r = await api('qr'); q.innerHTML = `<div class="qr">${r.svg.replace(/^<\?xml.*?\?>/, '')}</div><p class="note">Escanéalo con la cámara, o abre <code>${esc(r.url)}</code></p><button data-a="newkey">Desconectar todos los móviles</button>`; } catch (e) { q.textContent = e.message; }
}

// ---- dibujo ----
function render() {
  document.documentElement.dataset.skin = C.skin;
  const m = $('#main'), sx = m.scrollLeft, sy = m.scrollTop, f = document.activeElement, id = f && (f.id || f.dataset.t), at = f && f.selectionStart;
  m.innerHTML = tab === 'mix' ? mixView() : tab === 'voz' ? voiceView() : setView();
  m.scrollLeft = sx; m.scrollTop = sy;
  $$('nav button').forEach(b => b.setAttribute('aria-selected', b.dataset.tab === tab));
  if (id) { const n = document.getElementById(id) || $$('[data-t]').find(e => e.dataset.t === id); if (n) { n.focus(); try { n.setSelectionRange(at, at); } catch {} } }
  if (tab === 'aj') qr();
  if (dlg) dlg();
}
const D$ = $('#dlg');
function open_(f) { dlg = f; f(); if (!D$.open) D$.showModal(); }
D$.addEventListener('close', () => dlg = null);
D$.addEventListener('click', e => { if (e.target === D$ || e.target.closest('[data-x]')) D$.close(); });
const head = t => `<div class="dh"><b>${esc(t)}</b><button data-x>Cerrar</button></div>`;

function pickSrc(id) {
  open_(() => {
    const s = C.strips.find(s => s.id === id);
    if (!s) return D$.close();
    const o = (src, n, h) => `<button class="opt" data-src='${esc(JSON.stringify(src))}'><span>${esc(n)}${h ? `<small>${esc(h)}</small>` : ''}</span></button>`;
    D$.innerHTML = head('¿Qué suena en ' + s.name + '?') + `<div class="db2"><h2>Programas con sonido</h2>${D.apps.map(a => o({tipo: 'app', exe: a.exe}, a.title, a.on ? 'Sonando ahora' : a.exe)).join('') || '<p class="note">Abre el programa y haz que suene algo; aparecerá aquí.</p>'}
    <h2>Micrófonos</h2>${D.ins.map(d => o({tipo: 'mic', device: d.id}, d.name)).join('')}
    <h2>Todo el sonido</h2>${o({tipo: 'pc', except: ''}, 'Todo el PC', 'Incluye la música')}${D.apps.map(a => o({tipo: 'pc', except: a.exe}, 'Todo menos ' + a.title)).join('')}
    <h2>Canal</h2><div class="ln"><label for="dly">Retrasar al grabar</label><input id="dly" type="range" min="0" max="500" step="1" value="${s.delay}"><output>${s.delay} ms</output></div>
    <div class="ln"><button data-mv="-1">Mover a la izquierda</button><button data-mv="1">Mover a la derecha</button><button data-del>Eliminar canal</button></div></div>`;
    D$.onclick = e => {
      const b = e.target.closest('button');
      if (!b) return;
      if (b.dataset.src) {
        const src = JSON.parse(b.dataset.src), dup = src.tipo === 'app' && C.strips.some(x => x.id !== id && x.src.tipo === 'app' && x.src.exe === src.exe);
        set(['strips', '#' + id, 'src'], src);
        if (/^(Canal|Juego|Música|Chat|Micrófono)( \d+)?$/.test(s.name) && src.tipo === 'app' && s.name.startsWith('Canal')) set(['strips', '#' + id, 'name'], appName(src.exe).slice(0, 24));
        D$.close();
        if (dup) toast('Ese programa ya está en otro canal: si los dos van al mismo bus, sonará doble');
      } else if (b.dataset.mv) {
        const l = [...C.strips], i = l.findIndex(x => x.id === id), j = i + +b.dataset.mv;
        if (l[j]) { [l[i], l[j]] = [l[j], l[i]]; set(['strips'], l); }
      } else if ('del' in b.dataset) { D$.close(); set(['strips'], C.strips.filter(x => x.id !== id)); toast('Canal eliminado'); }
    };
    $('#dly').oninput = e => { e.target.nextElementSibling.textContent = e.target.value + ' ms'; set(['strips', '#' + id, 'delay'], +e.target.value, false); };
  });
}
function pickDev(g, k) {
  open_(() => {
    const o = C[g][k];
    D$.innerHTML = head(g === 'buses' ? 'Enviar ' + o.name + ' a' : 'Dispositivo de ' + o.name) + `<div class="db2">${g === 'buses' ? '<p class="note">Elige un cable virtual para que OBS o Discord reciban este bus. Si eliges tus cascos, lo oirás.</p>' : ''}<button class="opt" data-d="-"><span>${g === 'buses' ? 'A ningún sitio' : 'Quitar esta salida'}</span></button>${D.outs.map(d => `<button class="opt" data-d="${esc(d.id)}"><span>${esc(d.name)}</span></button>`).join('')}</div>`;
    D$.onclick = e => { const b = e.target.closest('[data-d]'); if (b) { set([g, k, 'device'], b.dataset.d); D$.close(); } };
  });
}
function rack(id) {
  open_(() => {
    const s = C.strips.find(s => s.id === id);
    if (!s) return D$.close();
    const spec = k => B.fx.find(f => f.kind === k), y = D$.scrollTop;
    const put = c => set(['strips', '#' + id, 'chain'], c);
    D$.innerHTML = head('Efectos de ' + s.name) + `<div class="db2"><div class="ln"><label for="fa">Añadir efecto</label><select id="fa" ${s.chain.length >= 16 ? 'disabled' : ''}><option value="">Elegir</option>${['Práctico', 'Creativo'].map(g => `<optgroup label="${g}s">${B.fx.filter(f => f.group === g).map(f => `<option value="${f.kind}">${esc(f.label)}: ${esc(f.hint)}</option>`).join('')}</optgroup>`).join('')}</select><button data-fxon>${s.fx_on ? 'Desactivar todos' : 'Activar todos'}</button></div>
    ${s.src.tipo === 'mic' ? '' : '<p class="note">En los programas, los efectos cambian lo que se graba, no lo que oyes.</p>'}
    ${s.chain.length ? '' : '<p class="note">Se aplican de arriba abajo. Para un micrófono funciona bien: reducción de ruido, quitar graves, compresor y limitador.</p><div><button class="ok" data-voz>Preparar el micrófono con esos cuatro</button></div>'}
    ${s.chain.map((n, i) => { const f = spec(n.kind); return `<div class="node ${n.on && s.fx_on ? '' : 'off'}"><div class="nh"><b>${esc(f.label)}</b><button data-n="${i}" data-do="up" aria-label="Subir" ${i ? '' : 'disabled'}>↑</button><button data-n="${i}" data-do="dn" aria-label="Bajar" ${i < s.chain.length - 1 ? '' : 'disabled'}>↓</button><button data-n="${i}" data-do="on" aria-pressed="${n.on}">${n.on ? 'Apagar' : 'Encender'}</button><button data-n="${i}" data-do="rm">Quitar</button></div>
    ${f.params.map(p => p.key === 'src' ? `<div class="pr"><label>${p.label}</label><select data-n="${i}" data-p="src">${C.strips.map((x, k) => x.id === id ? '' : `<option value="${k + 1}" ${n.p.src === k + 1 ? 'selected' : ''}>${esc(x.name)}</option>`).join('')}</select></div>` : `<div class="pr"><label>${esc(p.label)}</label><input type="range" data-n="${i}" data-p="${p.key}" min="${p.min}" max="${p.max}" step="${p.max - p.min > 100 ? 1 : p.max - p.min > 12 ? 0.5 : 0.1}" value="${n.p[p.key]}" aria-label="${esc(p.label)}" title="Doble clic: valor inicial"><output>${num(n.p[p.key], p.unit)}</output></div>`).join('')}</div>`; }).join('')}</div>`;
    D$.scrollTop = y;
    const node = (k, i) => { const f = spec(k), p = Object.fromEntries(f.params.map(q => [q.key, q.def])); if ('src' in p) p.src = C.strips.findIndex(x => x.id !== id) + 1; return {id: Math.max(0, ...C.strips.find(s => s.id === id).chain.map(n => n.id)) + 1 + (i || 0), kind: k, on: true, p}; };
    $('#fa').onchange = e => { if (e.target.value) put([...s.chain, node(e.target.value)]); };
    const mv = e => {
      const {n, p} = e.target.dataset;
      if (n === undefined || !p) return;
      const v = +e.target.value, f = spec(s.chain[n].kind).params.find(q => q.key === p);
      if (p !== 'src') e.target.nextElementSibling.textContent = num(v, f.unit);
      set(['strips', '#' + id, 'chain', '#' + s.chain[n].id, 'p', p], v, false);
    };
    D$.oninput = mv;
    D$.ondblclick = e => { const {n, p} = e.target.dataset; if (p && e.target.type === 'range') { e.target.value = spec(s.chain[n].kind).params.find(q => q.key === p).def; mv(e); } };
    D$.onclick = e => {
      const b = e.target.closest('button');
      if (!b) return;
      if ('fxon' in b.dataset) return set(['strips', '#' + id, 'fx_on'], !s.fx_on);
      if ('voz' in b.dataset) return put(['ruido', 'pasoalto', 'compresor', 'limitador'].map(node));
      const i = +b.dataset.n, c = [...s.chain];
      switch (b.dataset.do) {
        case 'up': [c[i - 1], c[i]] = [c[i], c[i - 1]]; return put(c);
        case 'dn': [c[i + 1], c[i]] = [c[i], c[i + 1]]; return put(c);
        case 'rm': return put(c.filter((_, k) => k !== i));
        case 'on': return set(['strips', '#' + id, 'chain', '#' + c[i].id, 'on'], !c[i].on);
      }
    };
  });
}

// ---- eventos ----
$('nav').onclick = async e => { const b = e.target.closest('[data-tab]'); if (!b) return; tab = b.dataset.tab; if (tab === 'aj') profiles = await api('profiles'); render(); };
$('#rec').onclick = () => act('rec');
const M = $('#main');
M.addEventListener('click', async e => {
  const b = e.target.closest('button');
  if (!b) return;
  const s = +(b.closest('[data-s]') || {dataset: {}}).dataset.s, S = s && C.strips.find(x => x.id === s), k = +b.dataset.k;
  const card = b.closest('[data-b],[data-o]'), g = card && ('b' in card.dataset ? 'buses' : 'outs'), gi = card && +(card.dataset.b ?? card.dataset.o);
  const flip = (l, i) => l.map((v, j) => j === i ? !v : v);
  if (b.dataset.v) return act('setvoice:' + vStrip + ':' + b.dataset.v);
  if (b.dataset.cat) { vCat = b.dataset.cat; return render(); }
  if (b.dataset.skin) return set(['skin'], b.dataset.skin);
  if (b.dataset.key) return grab(+b.dataset.key, b);
  try {
    switch (b.dataset.a) {
      case 'allbus': allBus = !allBus; return render();
      case 'src': return pickSrc(s);
      case 'out': if (!S.outs[k]) toast('Usa cascos: con altavoces, el micrófono se oiría a sí mismo'); return set(['strips', '#' + s, 'outs'], flip(S.outs, k));
      case 'bus': return set(['strips', '#' + s, 'buses'], flip(S.buses, k));
      case 'mute': return set(['strips', '#' + s, 'mute'], !S.mute);
      case 'solo': return set(['strips', '#' + s, 'solo'], !S.solo);
      case 'fx': return B.remote ? set(['strips', '#' + s, 'fx_on'], !S.fx_on) : rack(s);
      case 'voz': vStrip = s; tab = 'voz'; return render();
      case 'voff': return set(['strips', '#' + vStrip, 'voice_on'], false);
      case 'dev': return pickDev(g, gi);
      case 'addout': return pickDev('outs', k);
      case 'pmute': return set([g, gi, 'mute'], !C[g][gi].mute);
      case 'prec': if (recOn) return toast('Para la grabación antes de cambiar las pistas'); return set([g, gi, 'rec'], !C[g][gi].rec);
      case 'add': { const id = Math.max(0, ...C.strips.map(x => x.id)) + 1; set(['strips'], [...C.strips, {id, name: 'Canal ' + id, src: {tipo: 'nada'}, gain: 0, mute: false, solo: false, outs: Array(6).fill(false), buses: Array(6).fill(false), delay: 0, fx_on: true, chain: [], voice: '', voice_on: false}]); return pickSrc(id); }
      case 'psave': await api('profile', {do: 'save', name: $('#pn').value}); profiles = await api('profiles'); $('#pn').value = ''; toast('Perfil guardado'); return render();
      case 'pload': await api('profile', {do: 'load', name: b.dataset.n}); await refresh(true); return toast('Perfil cargado');
      case 'pdel': if (b.dataset.sure) { await api('profile', {do: 'delete', name: b.dataset.n}); profiles = await api('profiles'); return render(); } b.dataset.sure = 1; b.textContent = '¿Seguro?'; return;
      case 'orec': return void await api('open', {what: 'rec'});
      case 'ocable': return void await api('open', {what: 'cable'});
      case 'ocalls': return void await api('open', {what: 'calls'});
      case 'olog': return void await api('open', {what: 'log'});
      case 'newkey': await api('newkey', {}); await refresh(true); return toast('Los móviles ya no tienen acceso. Actívalo de nuevo para crear otra clave');
      case 'hadd': return set(['hotkeys'], [...C.hotkeys, {keys: '', action: ''}]);
      case 'hdel': return set(['hotkeys'], C.hotkeys.filter((_, i) => i !== +b.dataset.i));
    }
  } catch (x) { fail(x); }
});
M.addEventListener('input', e => {
  const t = e.target;
  if (t.dataset.g) { t.closest('.card').querySelector('.db').textContent = dbt(+t.value); set(JSON.parse(t.dataset.g), +t.value, false); }
  else if (t.dataset.w) { t.previousElementSibling.querySelector('.wv').textContent = Math.round(t.value * 100) + ' %'; const a = D.apps.find(a => a.exe.toLowerCase() === t.dataset.w.toLowerCase()); if (a) a.vol = +t.value; appVol(t.dataset.w, +t.value); }
  else if (t.id === 'vf') { vFind = t.value; render(); }
});
let av, avBusy;
async function appVol(exe, vol) { av = {exe, vol}; if (avBusy) return; avBusy = true; while (av) { const v = av; av = null; try { await api('app', v); } catch (e) { toast(e.message); } } avBusy = false; }
M.addEventListener('change', e => {
  const t = e.target;
  if (t.dataset.t) set(JSON.parse(t.dataset.t), t.value.trim() || 'Sin nombre');
  else if (t.id === 'vs') { vStrip = +t.value; render(); }
  else if (t.id === 'lat') set(['latency'], t.value);
  else if (t.id === 'al') set(['align'], t.checked);
  else if (t.id === 'mo') set(['remote'], t.checked);
  else if (t.id === 'rd') set(['rec_dir'], t.value.trim());
  else if (t.dataset.ha) set(['hotkeys', +t.dataset.ha, 'action'], t.value);
});
M.addEventListener('dblclick', e => { if (e.target.dataset.g) set(JSON.parse(e.target.dataset.g), 0); });
addEventListener('pointerdown', e => { if (e.target.type === 'range') drag = 1; });
for (const n of ['pointerup', 'pointercancel']) addEventListener(n, () => drag = 0);
function grab(i, b) {
  b.textContent = 'Pulsa las teclas…';
  const h = e => {
    e.preventDefault(); e.stopPropagation();
    if (['Control', 'Alt', 'Shift', 'Meta', 'AltGraph'].includes(e.key)) return;
    removeEventListener('keydown', h, true);
    const c = e.code, k = /^Key[A-Z]$/.test(c) ? c[3] : /^Digit\d$/.test(c) ? c[5] : /^Numpad\d$/.test(c) ? 'Num' + c[6] : /^F\d+$/.test(c) ? c : '';
    if (e.key === 'Escape' || !k) { if (!k && e.key !== 'Escape') toast('Usa una letra, un número o una tecla F'); return render(); }
    const m = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Win'].filter(Boolean);
    if (!m.length && !/^(F|Num)\d/.test(k)) { toast('Combínala con Ctrl, Alt o Shift'); return render(); }
    set(['hotkeys', i, 'keys'], [...m, k].join('+'));
  };
  addEventListener('keydown', h, true);
}

// ---- medidores ----
const lv = {};
function meter(el, key, pk) {
  const d = pk > 0 ? 20 * Math.log10(pk) : -60, v = Math.max(0, Math.min(1, (d + 60) / 66));
  lv[key] = Math.max(v, (lv[key] || 0) - 0.035);
  $('.mt i', el).style.transform = `scaleY(${1 - lv[key]})`;
}
function status(el, st, extra) {
  const n = $('.st', el), bad = st.s === 'mal', t = bad ? (st.m || 'Conectando…') : st.s === 'ok' ? extra : '';
  if (n.textContent !== t) n.textContent = t;
  n.classList.toggle('bad', bad);
}
async function tick() {
  try {
    const s = await api('state');
    if (lost > 3) toast('Conexión recuperada');
    lost = 0;
    if (s.rev !== rev && !queue.size && !busy) await refresh();
    if (tab === 'mix') {
      s.strips.forEach(x => { const el = $(`[data-s="${x.id}"]`); if (!el) return; meter(el, 's' + x.id, x.pk); $('.gr i', el).style.transform = `scaleY(${Math.min(1, x.gr / 30)})`; status(el, x.st, x.st.r ? `Recuperado ${x.st.r} ${x.st.r === 1 ? 'vez' : 'veces'}` : 'En marcha'); });
      s.buses.forEach((x, k) => { const el = $(`[data-b="${k}"]`); if (el) { meter(el, 'b' + k, x.pk); status(el, x.st, 'Enviando'); } });
      s.outs.forEach((x, k) => { const el = $(`[data-o="${k}"]`); if (el) { meter(el, 'o' + k, x.pk); status(el, x.st, 'Sonando'); } });
    }
    const d = $('#diag');
    if (d) d.textContent = `Procesador: ${Math.round(s.load * 100)} % de un núcleo. Pausas del sistema: ${s.late}. ` + s.strips.filter(x => x.st.s === 'ok').map(x => { const c = C.strips.find(y => y.id === x.id); return `${c ? c.name : ''}: cola ${x.ms.toFixed(0)} ms, reloj ${x.ppm >= 0 ? '+' : '−'}${Math.abs(x.ppm).toFixed(0)} ppm, cortes ${x.cuts}`; }).join('. ');
    $('#health').textContent = 'Audio ' + Math.round(s.load * 100) + ' %';
    const r = $('#rec'); recOn = !!s.rec;
    r.classList.toggle('on', recOn);
    const q = s.rec && Math.floor(s.rec.secs), z = n => String(n).padStart(2, '0');
    $('span', r).textContent = s.rec ? `Parar ${q >= 3600 ? Math.floor(q / 3600) + ':' : ''}${z(Math.floor(q / 60) % 60)}:${z(q % 60)}` : 'Grabar';
    if (seenNotice >= 0 && s.n !== seenNotice) toast(s.notice);
    seenNotice = s.n;
  } catch { if (++lost === 4) toast('Sin conexión con el mezclador. Reintentando…'); }
  setTimeout(tick, lost ? 800 : document.hidden ? 500 : 50);
}
async function devs() {
  try {
    const n = await api('devices');
    if (JSON.stringify(n) !== JSON.stringify(D) && !drag) { D = n; if (!queue.size && !(document.activeElement && document.activeElement.tagName === 'SELECT')) render(); }
  } catch {}
  setTimeout(devs, 2000);
}
(async () => {
  for (;;) try { B = await api('boot'); break; } catch (e) { $('#main').textContent = e.message; await new Promise(r => setTimeout(r, 1500)); }
  document.body.classList.toggle('remote', B.remote);
  await refresh(true);
  render(); tick(); devs();
})();

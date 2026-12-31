/* Logica pura de Schedule Zaza: fechas, repeticiones, recordatorios e ICS. Sin DOM, para poder probarla en Node. */
(function (root) {
  'use strict';
  const DAY = 86400000;
  const pad = n => String(n).padStart(2, '0');
  // Las fechas son textos AAAA-MM-DD y se calculan en UTC para que el cambio de hora no afecte.
  const toMs = s => Date.UTC(+s.slice(0, 4), +s.slice(5, 7) - 1, +s.slice(8, 10));
  const fromMs = ms => new Date(ms).toISOString().slice(0, 10);
  const add = (s, n) => fromMs(toMs(s) + n * DAY);
  const diff = (a, b) => Math.round((toMs(b) - toMs(a)) / DAY);
  const dow = s => (new Date(toMs(s)).getUTCDay() + 6) % 7; // 0 = lunes
  const weekStart = s => add(s, -dow(s));
  const localYmd = d => d.getFullYear() + '-' + pad(d.getMonth() + 1) + '-' + pad(d.getDate());
  const daysIn = (y, m) => new Date(Date.UTC(y, m, 0)).getUTCDate(); // m de 1 a 12
  const isDate = s => typeof s === 'string' && /^\d{4}-\d\d-\d\d$/.test(s) && !isNaN(toMs(s)) && fromMs(toMs(s)) === s;
  const uid = () => Date.now().toString(36) + Math.random().toString(36).slice(2, 9);

  function addMonths(s, n) {
    const t = +s.slice(0, 4) * 12 + (+s.slice(5, 7) - 1) + n;
    const y = Math.floor(t / 12), m = t % 12 + 1;
    return y + '-' + pad(m) + '-' + pad(Math.min(+s.slice(8), daysIn(y, m)));
  }

  function matches(rep, start, d) {
    if (d < start || (rep.until && d > rep.until)) return false;
    const n = Math.max(1, rep.n || 1);
    if (rep.freq === 'day') return diff(start, d) % n === 0;
    if (rep.freq === 'week') {
      const days = rep.days && rep.days.length ? rep.days : [dow(start)];
      return days.includes(dow(d)) && (diff(weekStart(start), weekStart(d)) / 7) % n === 0;
    }
    const months = (+d.slice(0, 4) - +start.slice(0, 4)) * 12 + (+d.slice(5, 7) - +start.slice(5, 7));
    const step = rep.freq === 'year' ? 12 * n : n;
    // Un dia 31 cae en el ultimo dia de los meses cortos.
    return months % step === 0 && addMonths(start, months) === d;
  }
  function occurs(t, d) {
    if (!t.date) return false;
    if (!t.rep) return t.date === d;
    return !(t.skip || []).includes(d) && matches(t.rep, t.date, d);
  }
  // Dias de una tarea entre dos fechas. Salta de repeticion en repeticion en vez de mirar todos los dias.
  function between(t, from, to) {
    if (!t.date) return [];
    if (!t.rep) return t.date >= from && t.date <= to ? [t.date] : [];
    const n = Math.max(1, t.rep.n || 1), out = [], put = d => { if (d >= from && d <= to && occurs(t, d)) out.push(d); };
    if (t.rep.until && t.rep.until < to) to = t.rep.until;
    const gap = Math.max(0, diff(t.date, from));
    if (t.rep.freq === 'day') for (let d = add(t.date, Math.ceil(gap / n) * n); d <= to; d = add(d, n)) put(d);
    else if (t.rep.freq === 'week') for (let w = add(weekStart(t.date), Math.floor(gap / (7 * n)) * 7 * n); w <= to; w = add(w, 7 * n)) for (let i = 0; i < 7; i++) put(add(w, i));
    else { const k = t.rep.freq === 'year' ? 12 * n : n; for (let i = Math.max(0, Math.floor(gap / 31 / k) - 1) * k, d; (d = addMonths(t.date, i)) <= to; i += k) put(d); }
    return out;
  }
  const isDone = (x, d, rep) => rep ? (x.doneDates || []).includes(d) : !!x.done;
  function setDone(x, d, rep, v) {
    if (!rep) { x.done = v; return; }
    x.doneDates = (x.doneDates || []).filter(k => k !== d);
    if (v) x.doneDates.push(d);
  }
  // Si el inicio no cae en los dias elegidos, se adelanta a la primera repeticion real.
  function alignStart(t) {
    if (!t.rep || !t.date) return;
    const find = () => { for (let i = 0, d = t.date; i <= 7 * (t.rep.n || 1) + 7; i++, d = add(d, 1)) if (matches(t.rep, t.date, d)) return d; };
    let d = find();
    if (!d) { t.rep.until = null; d = find(); } // la fecha de fin dejaba la serie sin ningun dia
    if (d) t.date = d;
  }
  // Falso cuando se han quitado todos los dias de una serie con final.
  function hasDays(t) {
    if (!t.rep || !t.rep.until) return true;
    for (let d = t.date; d <= t.rep.until; d = add(d, 1)) if (occurs(t, d)) return true;
    return false;
  }
  const forDay = (tasks, cal, d) => tasks.filter(t => t.cal === cal && (d === null ? !t.date : occurs(t, d))).sort((a, b) => a.order - b.order);

  function reminders(tasks, now, horizon = 400, cap = 1000) {
    const today = localYmd(now), out = [];
    for (const t of tasks) {
      if (!t.date || !t.time || t.remind == null) continue;
      for (const d of between(t, today, t.rep ? add(today, horizon - 1) : '9999-12-31')) {
        if (isDone(t, d, t.rep)) continue;
        const at = new Date(+d.slice(0, 4), +d.slice(5, 7) - 1, +d.slice(8), +t.time.slice(0, 2), +t.time.slice(3) - t.remind);
        if (at <= now) continue;
        out.push({ at: localYmd(at) + 'T' + pad(at.getHours()) + ':' + pad(at.getMinutes()), id: t.id, day: d, title: t.title, text: d.split('-').reverse().join('/') + ' ' + t.time });
      }
    }
    return out.sort((a, b) => a.at < b.at ? -1 : a.at > b.at ? 1 : 0).slice(0, cap);
  }

  // Tareas sueltas sin hacer de dias anteriores. Las repetidas no se tocan: ya vuelven solas.
  const overdue = (tasks, today) => tasks.filter(t => t.date && t.date < today && !t.rep && !t.done);

  // Pendientes de los proximos dias para el widget: { fecha: ['09:00 Titulo', ...] }
  // Con roll las tareas sin hacer pasan al dia siguiente, igual que hara la app al abrirse.
  function agenda(tasks, today, n = 30, roll = false) {
    const out = {}, days = {}, last = add(today, n - 1);
    for (let i = 0; i < n; i++) days[add(today, i)] = [];
    for (const t of tasks) {
      if (roll && t.date && !t.rep && !t.done) { for (let d = t.date > today ? t.date : today; d <= last; d = add(d, 1)) days[d].push(t); continue; }
      for (const d of between(t, today, last)) if (!isDone(t, d, t.rep)) days[d].push(t);
    }
    for (const d in days) {
      out[d] = days[d].sort((a, b) => (a.time || '99') < (b.time || '99') ? -1 : (a.time || '99') > (b.time || '99') ? 1 : a.order - b.order).map(t => (t.time ? t.time + ' ' : '') + t.title);
    }
    return out;
  }
  // Fecha que interesa abrir: la propia o, si se repite, la proxima.
  function nextDate(t, today) {
    if (!t.rep || t.date >= today) return t.date;
    for (let i = 0, d = today; i < 1500; i++, d = add(d, 1)) if (occurs(t, d)) return d;
    return t.date;
  }
  const plain = s => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  function search(tasks, q) {
    q = plain(q.trim()); if (!q) return [];
    return tasks.filter(t => plain([t.title, t.notes, ...t.subs.map(s => s.t)].join('\n')).includes(q)).sort((a, b) => (b.date || '0') < (a.date || '0') ? -1 : 1);
  }

  /* ---------- ICS ---------- */
  const CODES = ['MO', 'TU', 'WE', 'TH', 'FR', 'SA', 'SU'];
  const esc = s => String(s || '').replace(/\\/g, '\\\\').replace(/\r?\n/g, '\\n').replace(/([,;])/g, '\\$1');
  const unesc = s => s.replace(/\\([nN,;\\])/g, (_, c) => c.toLowerCase() === 'n' ? '\n' : c);
  const cmp = s => s.replace(/-/g, '');
  function fold(line) { // maximo 75 octetos por linea
    const enc = new TextEncoder(); let out = '', len = 0;
    for (const ch of line) {
      const b = enc.encode(ch).length;
      if (len + b > 74) { out += '\r\n '; len = 1; }
      out += ch; len += b;
    }
    return out;
  }
  function rrule(t) {
    const r = t.rep, p = ['FREQ=' + { day: 'DAILY', week: 'WEEKLY', month: 'MONTHLY', year: 'YEARLY' }[r.freq]];
    if (r.n > 1) p.push('INTERVAL=' + r.n);
    if (r.freq === 'week') p.push('BYDAY=' + (r.days && r.days.length ? r.days : [dow(t.date)]).map(i => CODES[i]).join(','));
    const dom = +t.date.slice(8);
    if (r.freq === 'month' && dom > 28) {
      const l = []; for (let i = 28; i <= dom; i++) l.push(i);
      p.push('BYMONTHDAY=' + l.join(','), 'BYSETPOS=-1');
    }
    if (r.until) p.push('UNTIL=' + cmp(r.until) + (t.time ? 'T235959' : ''));
    return p.join(';');
  }
  function toICS(tasks, now = new Date()) {
    const stamp = now.toISOString().replace(/[-:]/g, '').slice(0, 15) + 'Z';
    const L = ['BEGIN:VCALENDAR', 'VERSION:2.0', 'PRODID:-//Schedule Zaza//ES', 'CALSCALE:GREGORIAN'];
    for (const t of tasks) {
      if (!t.date) continue;
      const hm = t.time ? 'T' + t.time.replace(':', '') + '00' : '';
      const kind = t.time ? '' : ';VALUE=DATE';
      L.push('BEGIN:VEVENT', 'UID:' + (t.uid || t.id + '@schedule-zaza'), 'DTSTAMP:' + stamp, 'DTSTART' + kind + ':' + cmp(t.date) + hm, 'SUMMARY:' + esc(t.title));
      const notes = [t.notes || '', ...(t.subs || []).map(s => '- ' + s.t)].filter(Boolean).join('\n');
      if (notes) L.push('DESCRIPTION:' + esc(notes));
      if (t.rep) {
        L.push('RRULE:' + rrule(t));
        for (const s of t.skip || []) L.push('EXDATE' + kind + ':' + cmp(s) + hm);
      }
      if (t.time && t.remind != null) L.push('BEGIN:VALARM', 'ACTION:DISPLAY', 'DESCRIPTION:' + esc(t.title), 'TRIGGER:-PT' + t.remind + 'M', 'END:VALARM');
      L.push('END:VEVENT');
    }
    L.push('END:VCALENDAR');
    return L.map(fold).join('\r\n') + '\r\n';
  }
  // Hora de otra zona (TZID) pasada a la del movil. Si la zona no se reconoce se deja como esta.
  function fromZone(x, tz) {
    if (!x || !x.time || !tz) return x;
    try {
      const f = new Intl.DateTimeFormat('en-US', { timeZone: tz, hourCycle: 'h23', year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric' });
      const want = toMs(x.date) + (+x.time.slice(0, 2) * 60 + +x.time.slice(3)) * 60000;
      const off = ms => { const p = {}; f.formatToParts(ms).forEach(k => { p[k.type] = +k.value; }); return Date.UTC(p.year, p.month - 1, p.day, p.hour, p.minute) - ms; };
      let ms = want - off(want); ms = want - off(ms);
      const d = new Date(ms);
      return { date: localYmd(d), time: pad(d.getHours()) + ':' + pad(d.getMinutes()) };
    } catch (e) { return x; }
  }
  function icsDate(v) {
    const m = /^(\d{4})(\d\d)(\d\d)(?:T(\d\d)(\d\d)(\d\d)?(Z)?)?/.exec(v.trim());
    if (!m) return null;
    if (m[7]) {
      const d = new Date(Date.UTC(+m[1], m[2] - 1, +m[3], +m[4], +m[5]));
      return { date: localYmd(d), time: pad(d.getHours()) + ':' + pad(d.getMinutes()) };
    }
    const date = m[1] + '-' + m[2] + '-' + m[3];
    return isDate(date) ? { date, time: m[4] ? m[4] + ':' + m[5] : null } : null;
  }
  // Devuelve null cuando la regla usa algo que la app no sabe representar.
  function parseRule(v, start) {
    const p = Object.fromEntries(v.split(';').map(x => x.split('=')));
    const freq = { DAILY: 'day', WEEKLY: 'week', MONTHLY: 'month', YEARLY: 'year' }[p.FREQ];
    if (!freq || p.BYWEEKNO || p.BYYEARDAY || p.BYHOUR) return null;
    const r = { freq, n: Math.max(1, +p.INTERVAL || 1), days: [], until: null };
    const dom = +start.slice(8);
    if (p.BYDAY) {
      if (freq !== 'week') return null;
      r.days = p.BYDAY.split(',').map(c => CODES.indexOf(c));
      if (r.days.includes(-1)) return null;
    }
    if (p.BYMONTH && +p.BYMONTH !== +start.slice(5, 7)) return null;
    if (p.BYMONTHDAY) {
      const l = p.BYMONTHDAY.split(',').map(Number);
      const own = p.BYSETPOS === '-1' && l[0] === 28 && l[l.length - 1] === dom;
      if (!own && !(l.length === 1 && l[0] === dom)) return null;
    } else if (p.BYSETPOS) return null;
    if (p.UNTIL) { const u = icsDate(p.UNTIL); r.until = u && u.date; }
    if (p.COUNT) {
      let left = +p.COUNT, d = start, last = start; r.until = null;
      for (let i = 0; i < 40000 && left > 0; i++, d = add(d, 1)) if (matches(r, start, d)) { left--; last = d; }
      r.until = last;
    }
    return r;
  }
  function fromICS(text) {
    const lines = text.replace(/\r?\n[ \t]/g, '').split(/\r?\n/);
    const events = []; let e = null, alarm = false;
    for (const line of lines) {
      if (line === 'BEGIN:VEVENT') { e = { ex: [] }; continue; }
      if (!e) continue;
      if (line === 'BEGIN:VALARM') { alarm = true; continue; }
      if (line === 'END:VALARM') { alarm = false; continue; }
      if (line === 'END:VEVENT') { events.push(e); e = null; continue; }
      const m = /^([A-Z-]+)((?:;[^=:;]+=(?:"[^"]*"|[^:;]*))*):(.*)$/i.exec(line);
      if (!m) continue;
      const k = m[1].toUpperCase(), v = m[3], z = /;TZID="?([^";]+)/i.exec(m[2]), tz = z && z[1];
      if (alarm) {
        const a = /^-P(?:(\d+)W)?(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:\d+S)?)?$/.exec(v);
        if (k === 'TRIGGER' && a) e.remind = (+a[1] || 0) * 10080 + (+a[2] || 0) * 1440 + (+a[3] || 0) * 60 + (+a[4] || 0);
        else if (k === 'TRIGGER' && /^P(T0[SM]|0D)/.test(v)) e.remind = 0;
      } else if (k === 'SUMMARY') e.title = unesc(v);
      else if (k === 'DESCRIPTION') e.notes = unesc(v);
      else if (k === 'UID') e.uid = v;
      else if (k === 'DTSTART') { e.raw = icsDate(v); e.start = fromZone(e.raw, tz); }
      else if (k === 'DTEND') e.end = icsDate(v);
      else if (k === 'RRULE') e.rule = v;
      else if (k === 'STATUS') e.status = v;
      else if (k === 'RECURRENCE-ID') e.rid = fromZone(icsDate(v), tz);
      else if (k === 'EXDATE') v.split(',').forEach(x => { const d = fromZone(icsDate(x), tz); if (d) e.ex.push(d.date); });
    }
    const tasks = [], byUid = {}; let simplified = 0;
    for (const ev of events) {
      if (!ev.start || ev.rid || ev.status === 'CANCELLED') continue;
      const t = { uid: ev.uid || null, date: ev.start.date, time: ev.start.time, title: ev.title || 'Sin título', notes: ev.notes || '', rep: null, skip: ev.ex, remind: ev.start.time && ev.remind != null ? ev.remind : null };
      if (ev.rule) { t.rep = parseRule(ev.rule, t.date); if (!t.rep) simplified++;
        // Si el cambio de zona mueve el evento de dia, se mueven tambien los dias de la semana.
        else { const k = diff(ev.raw.date, t.date); t.rep.days = t.rep.days.map(x => (x + k + 7) % 7); } }
      else if (!t.time && ev.end && diff(t.date, ev.end.date) > 1) t.rep = { freq: 'day', n: 1, days: [], until: add(ev.end.date, -1) }; // varios dias; DTEND no se incluye
      if (ev.uid) byUid[ev.uid] = t;
      tasks.push(t);
    }
    for (const ev of events) { // cambios de una sola repeticion
      if (!ev.rid) continue;
      if (byUid[ev.uid]) byUid[ev.uid].skip.push(ev.rid.date);
      if (ev.status !== 'CANCELLED' && ev.start) tasks.push({ uid: ev.uid + '#' + ev.rid.date, date: ev.start.date, time: ev.start.time, title: ev.title || 'Sin título', notes: ev.notes || '', rep: null, skip: [], remind: ev.start.time && ev.remind != null ? ev.remind : null });
    }
    return { tasks, simplified };
  }

  // Limpia una copia de seguridad: solo pasan campos conocidos y con el tipo esperado.
  function cleanState(s) {
    if (!s || !Array.isArray(s.cals) || !Array.isArray(s.tasks)) throw new Error('formato');
    const str = (v, d = '') => typeof v === 'string' ? v : d;
    const dates = a => Array.isArray(a) ? a.filter(isDate) : [];
    const color = v => /^#[0-9a-f]{6}$/i.test(v) ? v : null;
    const cals = s.cals.filter(c => c && c.id).map(c => ({ id: String(c.id), name: str(c.name, 'Calendario') }));
    if (!cals.length) throw new Error('formato');
    const ids = new Set(cals.map(c => c.id));
    const tasks = s.tasks.filter(t => t && t.id && typeof t.title === 'string').map((t, i) => {
      const r = t.rep, date = isDate(t.date) ? t.date : null;
      return {
        id: String(t.id), uid: t.uid ? String(t.uid) : null, cal: ids.has(t.cal) ? t.cal : cals[0].id, date, title: t.title,
        done: !!t.done, doneDates: dates(t.doneDates), skip: dates(t.skip), color: color(t.color), notes: str(t.notes),
        subs: (Array.isArray(t.subs) ? t.subs : []).filter(x => x && typeof x.t === 'string').map(x => ({ id: String(x.id || uid()), t: x.t, done: !!x.done, doneDates: dates(x.doneDates) })),
        rep: date && r && ['day', 'week', 'month', 'year'].includes(r.freq) ? { freq: r.freq, n: Math.min(999, Math.max(1, Math.floor(+r.n) || 1)), days: Array.isArray(r.days) ? r.days.filter(d => Number.isInteger(d) && d >= 0 && d < 7) : [], until: isDate(r.until) ? r.until : null } : null,
        time: /^([01]\d|2[0-3]):[0-5]\d$/.test(t.time) ? t.time : null, remind: Number.isFinite(t.remind) && t.remind >= 0 ? t.remind : null,
        files: (Array.isArray(t.files) ? t.files : []).filter(f => f && f.id).map(f => ({ id: String(f.id), name: str(f.name, 'archivo'), type: str(f.type), size: +f.size || 0 })),
        order: Number.isFinite(t.order) ? t.order : i
      };
    });
    const g = s.settings || {};
    return { v: 1, cals, active: ids.has(s.active) ? s.active : cals[0].id, tasks, settings: { theme: str(g.theme, 'light'), accent: color(g.accent), roll: g.roll === true, view: ['day', 'week', 'month'].includes(g.view) ? g.view : 'week' } };
  }

  const api = { add, addMonths, diff, dow, weekStart, localYmd, isDate, uid, occurs, isDone, setDone, alignStart, hasDays, between, forDay, reminders, overdue, agenda, search, nextDate, toICS, fromICS, cleanState };
  if (typeof module !== 'undefined' && module.exports) module.exports = api; else root.Core = api;
})(this);

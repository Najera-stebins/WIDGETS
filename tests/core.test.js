const test = require('node:test'), a = require('node:assert/strict');
const C = require('../app/src/main/assets/www/core.js');
const T = o => ({ id: 'x', cal: 'c', title: 'T', date: '2026-01-31', order: 0, skip: [], doneDates: [], ...o });
const occ = (t, from, n) => Array.from({ length: n }, (_, i) => C.add(from, i)).filter(d => C.occurs(t, d));

test('semana y meses', () => {
  a.equal(C.weekStart('2027-01-03'), '2026-12-28');
  a.equal(C.addMonths('2026-01-31', 1), '2026-02-28');
  a.equal(C.addMonths('2026-01-15', -1), '2025-12-15');
});
test('repeticiones', () => {
  a.deepEqual(occ(T({ rep: { freq: 'month', n: 1 } }), '2026-01-01', 120), ['2026-01-31', '2026-02-28', '2026-03-31', '2026-04-30']);
  a.deepEqual(occ(T({ rep: { freq: 'day', n: 3 } }), '2026-01-30', 9), ['2026-01-31', '2026-02-03', '2026-02-06']);
  a.deepEqual(occ(T({ date: '2026-01-05', rep: { freq: 'week', n: 2, days: [0, 2] } }), '2026-01-01', 25), ['2026-01-05', '2026-01-07', '2026-01-19', '2026-01-21']);
  a.deepEqual(occ(T({ date: '2024-02-29', rep: { freq: 'year', n: 1 } }), '2025-01-01', 1200), ['2025-02-28', '2026-02-28', '2027-02-28', '2028-02-29']);
  a.deepEqual(occ(T({ rep: { freq: 'day', n: 1, until: '2026-02-02' }, skip: ['2026-02-01'] }), '2026-01-30', 9), ['2026-01-31', '2026-02-02']);
});
test('completar una repeticion no completa las demas', () => {
  const t = T({ rep: { freq: 'day', n: 1 } });
  C.setDone(t, '2026-02-01', t.rep, true);
  a.equal(C.isDone(t, '2026-02-01', t.rep), true); a.equal(C.isDone(t, '2026-02-02', t.rep), false);
});
test('recordatorios', () => {
  const now = new Date(2026, 0, 31, 9, 0);
  const r = C.reminders([T({ time: '00:05', remind: 10, date: '2026-02-01' }), T({ time: '08:00', remind: 0 }), T({ time: '10:00', remind: 0, rep: { freq: 'day', n: 1 }, doneDates: ['2026-01-31'] })], now, 3);
  a.deepEqual(r.map(x => x.at), ['2026-01-31T23:55', '2026-02-01T10:00', '2026-02-02T10:00']);
});
test('ICS ida y vuelta', () => {
  const src = [T({ title: 'Año, nuevo; ' + 'ñ'.repeat(80), notes: 'a\nb', time: '09:30', remind: 60, rep: { freq: 'month', n: 1, days: [], until: '2026-12-31' }, skip: ['2026-02-28'] }), T({ id: 'y', date: '2026-01-05', rep: { freq: 'week', n: 2, days: [0, 2], until: null } })];
  const ics = C.toICS(src);
  for (const l of ics.split('\r\n')) a.ok(Buffer.byteLength(l) <= 75);
  const { tasks, simplified } = C.fromICS(ics);
  a.equal(simplified, 0);
  tasks.forEach((t, i) => ['title', 'date', 'skip', 'rep'].forEach(k => a.deepEqual(t[k], src[i][k])));
  a.equal(tasks[0].time, '09:30'); a.equal(tasks[0].remind, 60); a.equal(tasks[0].notes, 'a\nb');
});
test('ICS externo: COUNT, regla no soportada y cambio de una repeticion', () => {
  const ev = (...l) => ['BEGIN:VEVENT', ...l, 'END:VEVENT'].join('\r\n');
  const r = C.fromICS([ev('UID:1', 'DTSTART;TZID=Europe/Madrid:20260105T100000', 'RRULE:FREQ=DAILY;COUNT=3', 'SUMMARY:A'),
    ev('UID:1', 'RECURRENCE-ID:20260106T100000', 'DTSTART:20260106T120000', 'SUMMARY:A2'),
    ev('UID:2', 'DTSTART;VALUE=DATE:20260105', 'RRULE:FREQ=MONTHLY;BYDAY=1MO', 'SUMMARY:B')].join('\r\n'));
  a.equal(r.tasks.length, 3); a.equal(r.simplified, 1);
  a.equal(r.tasks[0].rep.until, '2026-01-07'); a.deepEqual(r.tasks[0].skip, ['2026-01-06']); a.equal(r.tasks[2].time, '12:00');
});
test('copia de seguridad invalida', () => {
  a.throws(() => C.cleanState({})); a.throws(() => C.cleanState({ cals: [], tasks: [] }));
  const s = C.cleanState({ cals: [{ id: 'c' }], tasks: [{ id: 1, title: 'x', cal: 'no', date: '2026-02-31', color: 'red', time: '99:99' }] });
  a.equal(s.tasks[0].cal, 'c'); a.equal(s.tasks[0].date, null); a.equal(s.tasks[0].color, null); a.equal(s.tasks[0].time, null);
});
test('cambiar los dias de una serie quincenal no la deja sin inicio', () => {
  const t = T({ date: '2027-01-06', rep: { freq: 'week', n: 2, days: [0] } }); C.alignStart(t);
  a.equal(t.date, '2027-01-18'); a.ok(C.occurs(t, t.date));
  const u = T({ date: '2027-01-06', rep: { freq: 'week', n: 1, days: [0], until: '2027-01-08' } }); C.alignStart(u); a.ok(C.occurs(u, u.date));
});
test('ICS: zona horaria de otro pais y evento de varios dias', () => {
  const r = C.fromICS('BEGIN:VEVENT\r\nDTSTART;TZID=Asia/Tokyo:20270106T090000\r\nSUMMARY:A\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20270106\r\nDTEND;VALUE=DATE:20270109\r\nSUMMARY:B\r\nEND:VEVENT');
  const d = new Date(Date.UTC(2027, 0, 6, 0, 0)); a.equal(r.tasks[0].time, String(d.getHours()).padStart(2, '0') + ':00');
  a.deepEqual(occ(r.tasks[1], '2027-01-04', 9), ['2027-01-06', '2027-01-07', '2027-01-08']);
});
test('el widget cuenta con el traspaso automatico de pendientes', () => {
  const l = [T({ date: '2027-01-05' }), T({ date: '2027-01-06', done: true })];
  a.deepEqual(C.agenda(l, '2027-01-06', 2, true), { '2027-01-06': ['T'], '2027-01-07': ['T'] });
  a.deepEqual(C.agenda(l, '2027-01-06', 2), { '2027-01-06': [], '2027-01-07': [] });
});

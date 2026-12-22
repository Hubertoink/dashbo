import assert from 'node:assert/strict';
import { after, afterEach, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';

const server = await createServer({
  configFile: false, root: fileURLToPath(new URL('../', import.meta.url)),
  appType: 'custom', server: { middlewareMode: true, hmr: false, watch: null }
});
const { createVoiceEvents, createVoiceEvent, readNextVoiceEvent, readVoiceDay } = await server.ssrLoadModule('/src/lib/voiceCalendar.ts');
const previousTimezone = process.env.TZ;
process.env.TZ = 'Europe/Berlin';
after(() => { if (previousTimezone === undefined) delete process.env.TZ; else process.env.TZ = previousTimezone; });
after(() => server.close());
globalThis.isTauri = true;
globalThis.window = {crypto: globalThis.crypto, dispatchEvent(event) { assert.equal(event.type,'dashbo:calendar-created'); }};
globalThis.localStorage = {getItem: () => 'fixture-session'};
afterEach(clearMocks);

function row(title, start, end = null, allDay = false) {
  return {title, startAt: new Date(start).toISOString(), endAt: end && new Date(end).toISOString(), allDay};
}

function calendar(rows, status = {linked: false}) {
  let range;
  mockIPC((cmd, {method, path}) => {
    assert.equal(cmd, 'desktop_request');
    assert.equal(method, 'GET');
    if (path === '/outlook/dashbohub') return status;
    const url = new URL(path, 'http://calendar.invalid');
    assert.equal(url.pathname, '/events');
    range = ['from', 'to'].map(key => new Date(url.searchParams.get(key)));
    return rows;
  });
  return () => range;
}

test('the first future occurrence after midnight wins over an ongoing and a later appointment', async () => {
  const now = new Date('2026-12-31T23:57:00');
  const range = calendar([
    row('Später', '2027-01-03T11:00:00'),
    row('Dienst', '2026-12-31T22:00:00', '2027-01-01T04:00:00'),
    row('Zugfahrt', '2027-01-01T00:15:00')
  ]);
  assert.equal(await readNextVoiceEvent(now), 'Dein nächster Termin ist Zugfahrt, morgen um 0:15 Uhr.');
  assert.deepEqual(range(), [now, new Date('2027-12-31T23:57:00')]);
});

test('next includes an exact start and future all-day entries, and states its bound when empty', async () => {
  const now = new Date('2026-12-02T18:00:00');
  calendar([row('Training', now)]);
  assert.equal(await readNextVoiceEvent(now), 'Dein nächster Termin ist Training, heute um 18 Uhr.');
  calendar([row('Schulfest', '2026-12-03T00:00:00', null, true)]);
  assert.equal(await readNextVoiceEvent(now), 'Dein nächster Termin ist Schulfest, morgen ganztägig.');
  calendar([row('Vergangen', '2026-12-02T17:00:00'), row('Nach Ende', '2027-12-02T18:00:00')]);
  assert.match(await readNextVoiceEvent(now), /nächsten zwölf Monate.*keinen weiteren Termin/);
});

test('a day response is chronological, short and reports an unavailable linked calendar', async () => {
  const now = new Date('2026-12-02T18:00:00');
  calendar([row('Probe', '2026-12-03T19:00:00'), row('Zahnarzt', '2026-12-03T09:30:00'), row('Schwimmen', '2026-12-03T15:00:00')]);
  assert.equal(await readVoiceDay('2026-12-03', now), 'Morgen hast du um 9:30 Uhr Zahnarzt und um 15 Uhr Schwimmen. Ein weiterer Termin folgt.');
  calendar([]);
  assert.equal(await readVoiceDay('2026-12-03', now), 'Morgen ist dein Kalender frei.');
  calendar([], {linked:true, needsLogin:true});
  await assert.rejects(readNextVoiceEvent(now), /nicht vollständig lesen/);
});

const appointment = {
  title:'Probe', date:'2026-03-28', time:'15:15', endTime:null, allDay:false,
  location:null, personNames:[], category:null
};

function writer(calendarId, change = () => ({})) {
  const posts = [];
  mockIPC((cmd, {method,path,body}) => {
    assert.equal(cmd, 'desktop_request');
    if (method === 'GET' && path === '/outlook/dashbohub') return calendarId ? {linked:true,calendarId} : {linked:false};
    assert.equal(method, 'POST');
    assert.equal(path, calendarId ? '/outlook/dashbohub/events?calendarId=' + calendarId : '/events');
    posts.push(body);
    return {...body,id:42,recurrence:body.recurrence ? {
      freq:body.recurrence,interval:body.recurrenceInterval,until:body.recurrenceUntil,timeZone:body.recurrenceTimeZone
    } : null, ...change(body)};
  });
  return posts;
}

test('two appointments retain independent dates and times, invalid lists never start writing', async () => {
  const calls = writer(null);
  const first = {...appointment,title:'Essen',date:'2026-12-24',time:'16:00'};
  const second = {...appointment,title:'Brunch',date:'2026-12-25',time:'10:00'};
  await assert.rejects(createVoiceEvents([first,{...second,time:null}],null));
  assert.equal(calls.length,0);
  assert.equal(await createVoiceEvents([first,second],null), '2 Termine sind angelegt.');
  assert.deepEqual(calls.map(c=>[c.title,c.startAt]),[
    ['Essen','2026-12-24T15:00:00.000Z'],['Brunch','2026-12-25T09:00:00.000Z']
  ]);
});

test('batch stops at the first unconfirmed appointment', async () => {
  const calls = writer(null, body => body.title === 'B' ? {id:0} : {});
  await assert.rejects(createVoiceEvents(['A','B','C'].map(title=>({...appointment,title})), null), /1 von 3.*„B“/);
  assert.equal(calls.length,2);
});

test('all-day ranges include the local final day across spring DST, in either standard calendar', async () => {
  for (const id of [null, 73]) {
    const calls = writer(id);
    const message = await createVoiceEvent({...appointment,time:null,allDay:true,endDate:'2026-03-29'},id);
    assert.match(message, /28\. März 2026 bis zum 29\. März 2026 ganztägig/);
    assert.equal(calls.length, 1);
    assert.equal(calls[0].startAt, '2026-03-27T23:00:00.000Z');
    assert.equal(calls[0].endAt, '2026-03-29T21:59:59.999Z');
    assert.equal(calls[0].recurrence, undefined);
  }
});

test('spoken midnight closes the local end day, including year and daylight-saving boundaries', async () => {
  const posts = writer(null);
  for (const [date, endTime, endDate, expectedEnd] of [
    ['2026-12-31', '24:00', null, '2026-12-31T23:00:00.000Z'],
    ['2026-12-31', '00:00', null, '2026-12-31T23:00:00.000Z'],
    ['2026-12-31', '00:00', '2027-01-01', '2026-12-31T23:00:00.000Z'],
    ['2026-03-28', '24:00', '2026-03-29', '2026-03-29T22:00:00.000Z'],
    ['2026-12-04', '22:00', null, '2026-12-04T21:00:00.000Z'],
  ]) {
    await createVoiceEvent({...appointment, date, time:'19:00', endTime, endDate}, null);
    assert.equal(posts.at(-1).startAt, new Date(date + 'T19:00:00').toISOString());
    assert.equal(posts.at(-1).endAt, expectedEnd);
  }
});

test('timed multi-day weekly series and bounded monthly all-day series confirm the actual schedule', async () => {
  const calls = writer(44);
  const message = await createVoiceEvent({...appointment,time:'22:30',endTime:'07:15',endDate:'2026-03-29',
    recurrence:{freq:'weekly',interval:2,until:'2026-05-30'}},44);
  assert.match(message, /28\. März 2026 um 22:30 Uhr bis zum 29\. März 2026 um 7:15 Uhr/);
  assert.match(message, /alle 2 Wochen bis einschließlich 30\. Mai 2026/);
  assert.equal(calls[0].recurrence, 'weekly');
  assert.equal(calls[0].recurrenceInterval, 2);
  assert.equal(calls[0].recurrenceTimeZone,'Europe/Berlin');
  assert.equal(calls[0].recurrenceUntil, '2026-05-30T21:59:59.999Z');
  assert.equal(calls[0].startAt, '2026-03-28T21:30:00.000Z');
  assert.equal(calls[0].endAt, '2026-03-29T05:15:00.000Z');
  const monthly = await createVoiceEvent({...appointment,allDay:true,time:null,recurrence:{freq:'monthly',interval:1,until:'2026-12-28'}},44);
  assert.match(monthly, /ganztägig eingetragen.*monatlich bis einschließlich 28\. Dezember 2026/);
  assert.equal(calls[1].recurrenceUntil, '2026-12-28T22:59:59.999Z');
  assert.equal(calls[1].endAt, '2026-03-28T22:59:59.999Z');
  assert.equal(await createVoiceEvent(appointment,44), 'Termin ist angelegt.');
});

test('contradictory time ranges, nonexistent wall times and invalid rules never create an event', async () => {
  const posts = writer(null);
  for (const patch of [
    {endDate:'2026-03-27'}, {allDay:true,time:'12:00'}, {endTime:'10:00'}, {endDate:'2026-03-29'},
    {endTime:'24:01'}, {time:'24:00'},
    {endDate:'2026-03-29',endTime:'02:10'}, {endDate:'2026-02-31',endTime:'16:00'},
    {recurrence:{freq:'daily',interval:1,until:null}}, {recurrence:{freq:'weekly',interval:0,until:null}},
    {recurrence:{freq:'weekly',interval:1.5,until:null}},{recurrence:{freq:'weekly',interval:1,until:'2026-03-27'}},
  ]) await assert.rejects(createVoiceEvent({...appointment,...patch},null));
  await assert.rejects(createVoiceEvent(appointment,73),/Zielkalender/);
  assert.deepEqual(posts, []);
});

test('a calendar acknowledging a single event, wrong range or unbounded series does not trigger a retry or success', async () => {
  const args = {...appointment,allDay:true,time:null,endDate:'2026-03-29',recurrence:{freq:'weekly',interval:2,until:'2026-06-30'}};
  for (const patch of [
    {endAt:null}, {startAt:'2026-03-28T00:00:00Z'}, {title:'Anderer Termin'}, {allDay:false},
    {recurrence:null}, {recurrence:{freq:'weekly',interval:2,until:null}},
    {recurrence:{freq:'weekly',interval:2,until:'2026-06-30T21:59:59.999Z',timeZone:'UTC'}},
    {recurrence:{freq:'weekly',interval:1,until:'2026-06-30T21:59:59.999Z'}},
  ]) {
    const posts = writer(44, () => patch);
    await assert.rejects(createVoiceEvent(args,44), /Termindaten nicht bestätigt/);
    assert.equal(posts.length,1);
  }
});

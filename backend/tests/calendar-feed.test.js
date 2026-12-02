const { test } = require('node:test');
const assert = require('node:assert/strict');
const { renderEvent, timeZoneComponent } = require('../src/services/calendarSyncService');
const { normalizeEventForSync, makeGooglePayload, makeOutlookPayload } = require('../src/services/calendarProviderSyncService');

const zone = 'Europe/Berlin';
const series = { id: 1, title: 'Tennis', start_at: '2026-10-13T16:00:00Z', end_at: '2026-10-13T17:00:00Z',
  recurrence_freq: 'weekly', recurrence_interval: 2, recurrence_until: '2026-11-10T22:59:59.999Z', recurrence_time_zone: zone };

test('timed feed uses local TZID on start, end and exceptions and UTC on UNTIL', () => {
  const ics = renderEvent(series, 1, new Map([[1, ['2026-10-27T17:00:00Z']]]));
  for (const line of ['DTSTART;TZID=Europe/Berlin:20261013T180000', 'DTEND;TZID=Europe/Berlin:20261013T190000',
    'EXDATE;TZID=Europe/Berlin:20261027T180000', 'RRULE:FREQ=WEEKLY;INTERVAL=2;UNTIL=20261110T225959Z']) {
    assert.ok(ics.split('\r\n').includes(line), line);
  }
  const def = timeZoneComponent(zone);
  assert.ok(def.includes('TZID:Europe/Berlin\r\n') && def.includes('BEGIN:DAYLIGHT') && def.includes('BEGIN:STANDARD'));
});

test('all-day feed and both providers share inclusive local start and exclusive local end', () => {
  const start = '2026-03-27T23:00:00Z', end = '2026-03-29T21:59:59.999Z';
  const allDay = {...series, all_day: true, start_at: start, end_at: end, recurrence_until: '2026-04-03T22:30:00Z'};
  const lines = renderEvent(allDay, 1, new Map([[1, ['2026-04-03T22:00:00Z']]])).split('\r\n');
  for (const line of ['DTSTART;VALUE=DATE:20260328','DTEND;VALUE=DATE:20260330','EXDATE;VALUE=DATE:20260404',
    'RRULE:FREQ=WEEKLY;INTERVAL=2;UNTIL=20260404']) assert.ok(lines.includes(line), line);
  const match = renderEvent({...allDay, recurrence_freq: null, recurrence_time_zone: null, parent_zone: zone}, 1, new Map());
  assert.ok(match.includes('DTSTART;VALUE=DATE:20260328'));
  for (const meta of [{recurrence:{timeZone: zone}}, {parentTimeZone: zone}]) {
    const e = normalizeEventForSync({id: 1, title: 'Wochenende', startAt: start, endAt: end, allDay: true, ...meta});
    assert.deepEqual(makeGooglePayload(e).start, {date:'2026-03-28'});
    assert.deepEqual(makeGooglePayload(e).end, {date:'2026-03-30'});
    assert.equal(makeOutlookPayload(e).start.dateTime, '2026-03-28T00:00:00');
    assert.equal(makeOutlookPayload(e).end.dateTime, '2026-03-30T00:00:00');
  }
});

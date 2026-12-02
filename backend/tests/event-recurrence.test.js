const { test } = require('node:test');
const assert = require('node:assert/strict');
const { expandRecurringEvent, validateSchedule, movedExceptionStart } = require('../src/services/eventRecurrence');

const weekly = { freq: 'weekly', interval: 1, until: null, timeZone: 'Europe/Berlin' };
const event = { id: 8, startAt: '2026-10-13T16:00:00.000Z', endAt: '2026-10-13T17:00:00.000Z', recurrence: weekly };
const read = (e, from, to, skip) => expandRecurringEvent(e, new Date(from), new Date(to), skip);

test('biweekly 18:00 survives fall DST and includes the last start exactly', () => {
  const until = '2026-11-10T17:00:00.000Z';
  const rows = read({...event, recurrence: {...weekly, interval: 2, until}}, '2026-10-01', '2026-12-01');
  assert.deepEqual(rows.map(e => e.startAt), [event.startAt, '2026-10-27T17:00:00.000Z', until]);
  assert.equal(rows[1].endAt, '2026-10-27T18:00:00.000Z');
  assert.equal(rows[1].seriesStartAt, event.startAt);
  assert.equal(rows[1].seriesEndAt, event.endAt);
  const utc = read({...event, recurrence: {...weekly, timeZone: null}}, '2026-10-27', '2026-10-28');
  assert.equal(utc[0].startAt, '2026-10-27T16:00:00.000Z');
});

test('moving an anchor preserves weekly and clamped monthly exception positions', () => {
  const monthly = { ...event, startAt: '2026-01-31T17:00:00Z', recurrence: {...weekly, freq:'monthly'} };
  assert.equal(movedExceptionStart(monthly, '2026-01-20T19:00:00Z', '2026-02-28T17:00:00Z'), '2026-02-20T19:00:00.000Z');
  assert.equal(movedExceptionStart(event, '2026-10-15T17:00:00Z', '2026-10-27T17:00:00Z'), '2026-10-29T18:00:00.000Z');
});

test('anchored local month-end recovers the 31st after February and follows DST', () => {
  const rows = read({...event, startAt: '2026-01-31T17:00:00Z', endAt: null, recurrence: {...weekly, freq: 'monthly'}},
    '2026-02-01', '2026-04-01');
  assert.deepEqual(rows.map(e => e.startAt), ['2026-02-28T17:00:00.000Z', '2026-03-31T16:00:00.000Z']);
});

test('overlapping all-day weekend keeps local end time across spring DST and respects exceptions', () => {
  const e = {...event, allDay: true, startAt: '2026-03-20T23:00:00.000Z', endAt: '2026-03-22T22:59:59.999Z',
    recurrence: {...weekly, until: '2026-03-27T23:00:00.000Z'}};
  const rows = read(e, '2026-03-29T11:00:00Z', '2026-03-29T13:00:00Z');
  assert.deepEqual(rows.map(e => [e.startAt, e.endAt]), [['2026-03-27T23:00:00.000Z', '2026-03-29T21:59:59.999Z']]);
  assert.equal(read(e, '2026-03-29T11:00:00Z', '2026-03-29T13:00:00Z', new Set([rows[0].startAt])).length, 0);
});

test('invalid end, interval or time zone cannot create an expanded series', () => {
  const schedule = { startAt: event.startAt, recurrence: 'weekly' };
  for (const patch of [{ recurrenceInterval: 0 }, { recurrenceUntil: '2026-01-01T12:00:00Z' },
    { recurrenceTimeZone: 'Foo/Bar' }, { endAt: '2026-01-01T12:00:00Z' }, { recurrence: null, recurrenceInterval: 2 }]) {
    assert.throws(() => validateSchedule({...schedule, ...patch}), { status: 400 });
  }
});

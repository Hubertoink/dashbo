const { Temporal } = require('@js-temporal/polyfill');

function civilTime(value, zone = 'UTC') {
  return Temporal.Instant.fromEpochMilliseconds(new Date(value).getTime()).toZonedDateTimeISO(zone || 'UTC').toPlainDateTime();
}

function allDayDates(startAt, endAt, zone) {
  return {
    start: civilTime(startAt, zone).toPlainDate().toString(),
    end: civilTime(endAt ?? startAt, zone).toPlainDate().add({ days: 1 }).toString(),
  };
}

function invalid(code) {
  return Object.assign(new Error(code), { status: 400 });
}

function validateSchedule({ startAt, endAt, recurrence, recurrenceInterval = 1, recurrenceUntil, recurrenceTimeZone }) {
  const startMs = new Date(startAt).getTime();
  if (endAt && new Date(endAt).getTime() < startMs) throw invalid('invalid_end');
  if (!Number.isInteger(recurrenceInterval) || recurrenceInterval < 1 || recurrenceInterval > 2147483647 ||
      (recurrenceUntil && new Date(recurrenceUntil).getTime() < startMs) ||
      (!recurrence && (recurrenceInterval !== 1 || recurrenceUntil || recurrenceTimeZone))) {
    throw invalid('invalid_recurrence');
  }
  if (recurrenceTimeZone != null) {
    try {
      if (!recurrenceTimeZone || /^[+-]/.test(recurrenceTimeZone)) throw new Error();
      Temporal.Instant.from(startAt).toZonedDateTimeISO(recurrenceTimeZone);
    } catch { throw invalid('invalid_recurrence_time_zone'); }
  }
}

const weekMs = 7 * 86400000;

function expandRecurringEvent(event, from, to, exceptions) {
  const { freq, interval, until, timeZone } = event.recurrence;
  const zone = timeZone || 'UTC';
  const baseMs = Date.parse(event.startAt);
  const endMs = event.endAt ? Date.parse(event.endAt) : null;
  const durationMs = endMs === null ? 0 : endMs - baseMs;
  const civil = ms => civilTime(ms, zone);
  const anchor = civil(baseMs);
  const wallDuration = endMs === null ? null : anchor.until(civil(endMs));
  const earliest = from.getTime() - durationMs;
  const earliestMonth = new Date(earliest);
  const baseUtc = new Date(baseMs);
  const rough = freq === 'weekly' ? Math.floor((earliest - baseMs) / weekMs) :
    (earliestMonth.getUTCFullYear() - baseUtc.getUTCFullYear()) * 12 + earliestMonth.getUTCMonth() - baseUtc.getUTCMonth();
  const last = Math.min(to.getTime(), until ? Date.parse(until) : Infinity);
  const out = [];
  // Start one interval earlier to cover changes in UTC offset at either end.
  for (let n = Math.max(0, Math.floor(rough / interval) - 1); out.length < 600; n++) {
    const offset = n * interval;
    let local;
    try {
      local = anchor.add(freq === 'weekly' ? { weeks: offset } : { months: offset });
    } catch (error) {
      if (error instanceof RangeError) break; // The next occurrence exceeds the supported date range.
      throw error;
    }
    const start = n === 0 ? baseMs : local.toZonedDateTime(zone).epochMilliseconds;
    if (start > last) break;
    let end = n === 0 ? endMs : wallDuration && local.add(wallDuration).toZonedDateTime(zone).epochMilliseconds;
    if (end !== null && end < start) end = start + durationMs;
    if ((end ?? start) < from.getTime()) continue;
    const startAt = new Date(start).toISOString();
    if (!exceptions?.has(startAt)) {
      out.push({ ...event, seriesStartAt: event.startAt, seriesEndAt: event.endAt, startAt, endAt: end === null ? null : new Date(end).toISOString(),
        occurrenceId: `${event.id}:${startAt}` });
    }
  }
  return out;
}

// An exception belongs to an ordinal in the series. A monthly series on the
// 31st can have an exception on the 28th, so shifting milliseconds loses it.
function movedExceptionStart(original, newStart, occurrence) {
  const { freq, timeZone } = original.recurrence;
  const zone = timeZone || 'UTC';
  const first = civilTime(original.startAt, zone);
  const previous = civilTime(occurrence, zone);
  const offset = freq === 'weekly'
    ? { weeks: Math.round(first.toPlainDate().until(previous.toPlainDate()).days / 7) }
    : { months: (previous.year - first.year) * 12 + previous.month - first.month };
  if (!offset.weeks && !offset.months) return new Date(newStart).toISOString();
  return new Date(civilTime(newStart, zone).add(offset).toZonedDateTime(zone).epochMilliseconds).toISOString();
}

module.exports = { validateSchedule, expandRecurringEvent, civilTime, allDayDates, movedExceptionStart };

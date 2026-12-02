const { getPool } = require('../db');
const { validateSchedule, expandRecurringEvent, movedExceptionStart } = require('./eventRecurrence');

function uniqueNumbers(input) {
  const out = [];
  const seen = new Set();
  for (const x of input) {
    const n = Number(x);
    if (!Number.isFinite(n)) continue;
    if (seen.has(n)) continue;
    seen.add(n);
    out.push(n);
  }
  return out;
}

function normalizePersonIds({ personIds, personId }) {
  if (Array.isArray(personIds)) return uniqueNumbers(personIds).filter((n) => Number.isInteger(n) && n > 0);
  if (personId == null) return [];
  const n = Number(personId);
  return Number.isInteger(n) && n > 0 ? [n] : [];
}

async function assertPersonsBelongToCalendar({ pool, calendarId, personIds }) {
  if (!personIds || personIds.length === 0) return;
  const ids = uniqueNumbers(personIds);
  const r = await pool.query('SELECT id FROM persons WHERE calendar_id = $1 AND id = ANY($2::bigint[]);', [calendarId, ids]);
  if (r.rowCount !== ids.length) {
    const err = new Error('invalid_person');
    err.status = 400;
    throw err;
  }
}

function toEventFromRows(rows) {
  if (!rows || rows.length === 0) return null;
  const row0 = rows[0];

  const tagId = row0.tag_id != null ? Number(row0.tag_id) : null;
  const recurrenceFreq = row0.recurrence_freq ? String(row0.recurrence_freq) : null;
  const recurrenceInterval = row0.recurrence_interval != null ? Number(row0.recurrence_interval) : 1;
  const recurrenceUntil = row0.recurrence_until ? new Date(row0.recurrence_until).toISOString() : null;

  const startAt = new Date(row0.start_at).toISOString();
  const endAt = row0.end_at ? new Date(row0.end_at).toISOString() : null;
  const createdAt = row0.created_at ? new Date(row0.created_at).toISOString() : null;
  const updatedAt = row0.updated_at ? new Date(row0.updated_at).toISOString() : null;

  const id = Number(row0.id);

  const persons = [];
  const seen = new Set();
  for (const r of rows) {
    const pid = r.person_id != null ? Number(r.person_id) : null;
    if (!pid || seen.has(pid)) continue;
    seen.add(pid);
    persons.push({ id: pid, name: r.person_name, color: r.person_color });
  }

  return {
    id,
    occurrenceId: `${id}:${startAt}`,
    title: row0.title,
    description: row0.description,
    location: row0.location,
    startAt,
    endAt,
    allDay: row0.all_day,
    ...(row0.parent_zone ? { parentTimeZone: row0.parent_zone } : {}),
    recurrence: recurrenceFreq
      ? {
          freq: recurrenceFreq,
          interval: Number.isFinite(recurrenceInterval) && recurrenceInterval > 0 ? recurrenceInterval : 1,
          until: recurrenceUntil,
          timeZone: row0.recurrence_time_zone ?? null,
        }
      : null,
    persons,
    // Backwards compatibility for old clients
    person: persons[0] ?? null,
    tag: tagId
      ? {
          id: tagId,
          name: row0.tag_name,
          color: row0.tag_color,
        }
      : null,
    createdAt,
    updatedAt,
  };
}

function groupEvents(rows) {
  /** @type {Map<number, any[]>} */
  const byId = new Map();
  for (const r of rows) {
    const id = Number(r.id);
    const arr = byId.get(id);
    if (arr) arr.push(r);
    else byId.set(id, [r]);
  }
  return Array.from(byId.values()).map(toEventFromRows).filter(Boolean);
}

async function calendarTransaction(write) {
  const client = await getPool().connect();
  try {
    await client.query('BEGIN');
    const result = await write(client);
    await client.query('COMMIT');
    return result;
  } catch (error) {
    await client.query('ROLLBACK');
    throw error;
  } finally {
    client.release();
  }
}

async function getEventById({ calendarId, id, pool = getPool() }) {
  const result = await pool.query(
    `
    SELECT e.*, parent.recurrence_time_zone AS parent_zone,
      t.id AS tag_id, t.name AS tag_name, t.color AS tag_color,
      p.id AS person_id, p.name AS person_name, p.color AS person_color
    FROM events e
    LEFT JOIN event_recurrence_exceptions x ON x.replacement_event_id=e.id AND x.calendar_id=e.calendar_id
    LEFT JOIN events parent ON parent.id=x.event_id AND parent.calendar_id=e.calendar_id
    LEFT JOIN tags t ON t.id = e.tag_id AND t.calendar_id = e.calendar_id
    LEFT JOIN event_persons ep ON ep.event_id = e.id
    LEFT JOIN persons p ON p.id = ep.person_id AND p.calendar_id = e.calendar_id
    WHERE e.id = $1 AND e.calendar_id = $2;
    `,
    [id, calendarId]
  );
  if (result.rowCount === 0) return null;
  return toEventFromRows(result.rows);
}

async function listEventsBetween({ calendarId, from, to }) {
  const pool = getPool();

  // If from/to not provided, return recent-ish events (next 30 days)
  const effectiveFrom = from || new Date(Date.now() - 7 * 24 * 3600 * 1000);
  const effectiveTo = to || new Date(Date.now() + 30 * 24 * 3600 * 1000);

  const result = await pool.query(
    `
    SELECT e.*, parent.recurrence_time_zone AS parent_zone,
      t.id AS tag_id, t.name AS tag_name, t.color AS tag_color,
      p.id AS person_id, p.name AS person_name, p.color AS person_color
    FROM events e
    LEFT JOIN event_recurrence_exceptions x ON x.replacement_event_id=e.id AND x.calendar_id=e.calendar_id
    LEFT JOIN events parent ON parent.id=x.event_id AND parent.calendar_id=e.calendar_id
    LEFT JOIN tags t ON t.id = e.tag_id AND t.calendar_id = e.calendar_id
    LEFT JOIN event_persons ep ON ep.event_id = e.id
    LEFT JOIN persons p ON p.id = ep.person_id AND p.calendar_id = e.calendar_id
    WHERE e.calendar_id = $1 AND (
      -- Non-recurring events:
      -- If end_at is NULL, treat it as a point-in-time event at start_at.
      (
        e.recurrence_freq IS NULL
        AND (
          (e.end_at IS NULL AND e.start_at >= $2 AND e.start_at <= $3)
          OR (e.end_at IS NOT NULL AND e.start_at <= $3 AND e.end_at >= $2)
        )
      )
      OR (
        e.recurrence_freq IS NOT NULL
        AND e.start_at <= $3
        AND (e.recurrence_until IS NULL OR e.recurrence_until +
             COALESCE(e.end_at - e.start_at, interval '0') +
             CASE WHEN e.recurrence_time_zone IS NOT NULL AND e.end_at IS NOT NULL THEN interval '48 hours' ELSE interval '0' END >= $2)
      )
    )
    ORDER BY e.start_at ASC, p.sort_order ASC, p.name ASC;
    `,
    [calendarId, effectiveFrom.toISOString(), effectiveTo.toISOString()]
  );

  const baseEvents = groupEvents(result.rows);

  const recurringIds = baseEvents.filter((e) => e && e.recurrence).map((e) => Number(e.id)).filter((n) => Number.isFinite(n));
  /** @type {Map<number, Set<string>>} */
  const skipByEventId = new Map();

  if (recurringIds.length > 0) {
    // An exception can start before this range while its multi-day occurrence overlaps it.
    const longest = baseEvents.reduce((max, e) => Math.max(max,
      e.recurrence && e.endAt ? Date.parse(e.endAt) - Date.parse(e.startAt) + (e.recurrence.timeZone ? 48 * 3600000 : 0) : 0), 0);
    const ex = await pool.query(
      `
      SELECT event_id, occurrence_start_at
      FROM event_recurrence_exceptions
      WHERE calendar_id = $1
        AND event_id = ANY($2::bigint[])
        AND occurrence_start_at >= $3
        AND occurrence_start_at <= $4;
      `,
      [calendarId, recurringIds, new Date(effectiveFrom.getTime() - longest).toISOString(), effectiveTo.toISOString()]
    );
    for (const r of ex.rows) {
      const eventId = Number(r.event_id);
      const occIso = r.occurrence_start_at ? new Date(r.occurrence_start_at).toISOString() : null;
      if (!Number.isFinite(eventId) || !occIso) continue;
      const set = skipByEventId.get(eventId) ?? new Set();
      set.add(occIso);
      skipByEventId.set(eventId, set);
    }
  }

  const expanded = [];
  for (const e of baseEvents) {
    if (e.recurrence) {
      expanded.push(...expandRecurringEvent(e, effectiveFrom, effectiveTo, skipByEventId.get(Number(e.id)) ?? null));
    } else {
      // normalize occurrenceId for non-recurring too
      expanded.push({ ...e, occurrenceId: `${e.id}:${e.startAt}` });
    }
  }

  expanded.sort((a, b) => new Date(a.startAt).getTime() - new Date(b.startAt).getTime());
  return expanded;
}

const changedEvent = () => Object.assign(new Error('event_changed'), { status: 409 });

async function lockEvent(pool, calendarId, id, expectedUpdatedAt) {
  const locked = await pool.query('SELECT * FROM events WHERE id=$1 AND calendar_id=$2 FOR UPDATE', [id, calendarId]);
  const row = locked.rows[0];
  if (expectedUpdatedAt && (!row || new Date(row.updated_at).getTime() !== Date.parse(expectedUpdatedAt))) throw changedEvent();
  return row;
}

async function touchSeries(pool, calendarId, id) {
  await pool.query("UPDATE events SET updated_at=GREATEST(clock_timestamp(), updated_at + interval '1 millisecond') WHERE id=$1 AND calendar_id=$2", [id, calendarId]);
}

async function patchEventOccurrence({ calendarId, userId, id, occurrenceStartAt, patch, expectedUpdatedAt }) {

  if (!occurrenceStartAt || Number.isNaN(new Date(occurrenceStartAt).getTime())) {
    const err = new Error('invalid_occurrence');
    err.status = 400;
    throw err;
  }

  return calendarTransaction(async pool => {
    if (!await lockEvent(pool, calendarId, id, expectedUpdatedAt)) return null;
    const base = await getEventById({ pool, calendarId, id });
    if (!base) return null;
    if (!base.recurrence) {
      const err = new Error('not_recurring');
      err.status = 400;
      throw err;
    }

    // Build a non-recurring replacement event for that single occurrence.
    const title = patch.title !== undefined ? patch.title : base.title;
    const description = patch.description !== undefined ? patch.description : base.description;
    const location = patch.location !== undefined ? patch.location : base.location;
    const allDay = patch.allDay !== undefined ? Boolean(patch.allDay) : Boolean(base.allDay);

    const occStartIso = new Date(occurrenceStartAt).toISOString();
    const instance = expandRecurringEvent(base, new Date(occStartIso), new Date(occStartIso))
      .find(event => event.startAt === occStartIso);
    if (!instance) throw Object.assign(new Error('invalid_occurrence'), { status: 400 });
    const startAt = patch.startAt !== undefined ? new Date(patch.startAt).toISOString() : occStartIso;
    const endAt = patch.endAt !== undefined ? (patch.endAt ? new Date(patch.endAt).toISOString() : null) : instance.endAt;
    validateSchedule({ startAt, endAt });

    const personsProvided = patch.personIds !== undefined || patch.personId !== undefined;
    const normalizedPersonIds = personsProvided
      ? normalizePersonIds({ personIds: patch.personIds, personId: patch.personId })
      : normalizePersonIds({ personIds: base.persons?.map((p) => p.id) ?? [], personId: null });

    const tagId = patch.tagId !== undefined ? patch.tagId ?? null : base.tag?.id ?? null;

    if (tagId != null) {
      const ok = await pool.query('SELECT 1 FROM tags WHERE id = $1 AND calendar_id = $2;', [tagId, calendarId]);
      if (ok.rowCount === 0) {
        const err = new Error('invalid_tag');
        err.status = 400;
        throw err;
      }
    }

    await assertPersonsBelongToCalendar({ pool, calendarId, personIds: normalizedPersonIds });

    const old = await pool.query('SELECT replacement_event_id FROM event_recurrence_exceptions WHERE calendar_id=$1 AND event_id=$2 AND occurrence_start_at=$3', [calendarId, id, occStartIso]);
    if (expectedUpdatedAt && old.rowCount) throw changedEvent();
    if (old.rows[0]?.replacement_event_id) {
      await pool.query('DELETE FROM events WHERE calendar_id=$1 AND id=$2', [calendarId, old.rows[0].replacement_event_id]);
    }
    await touchSeries(pool, calendarId, id);
    const primaryPersonId = normalizedPersonIds[0] ?? null;
    const result = await pool.query(
      `
      INSERT INTO events (calendar_id, user_id, title, description, location, start_at, end_at, all_day, tag_id, person_id, recurrence_freq, recurrence_interval, recurrence_until)
      VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
      RETURNING id;
      `,
      [
        calendarId,
        userId ?? null,
        title,
        description ?? null,
        location ?? null,
        startAt,
        endAt,
        Boolean(allDay),
        tagId,
        primaryPersonId,
        null,
        1,
        null,
      ]
    );

    const replacementId = Number(result.rows[0].id);

    if (normalizedPersonIds.length > 0) {
      for (const pid of normalizedPersonIds) {
        await pool.query('INSERT INTO event_persons (event_id, person_id) VALUES ($1, $2) ON CONFLICT DO NOTHING;', [replacementId, pid]);
      }
    }

    await pool.query(
      `
      INSERT INTO event_recurrence_exceptions (calendar_id, event_id, occurrence_start_at, replacement_event_id, updated_at)
      VALUES ($1, $2, $3, $4, NOW())
      ON CONFLICT (event_id, occurrence_start_at)
      DO UPDATE SET replacement_event_id = EXCLUDED.replacement_event_id, updated_at = NOW();
      `,
      [calendarId, id, occStartIso, replacementId]
    );

    return getEventById({ pool, calendarId, id: replacementId });
  });
}

async function insertEvent({
  calendarId,
  createdByUserId,
  title,
  description,
  location,
  startAt,
  endAt,
  allDay,
  tagId,
  personId,
  personIds,
  recurrence,
  recurrenceInterval = 1,
  recurrenceUntil = null,
  recurrenceTimeZone = null,
}) {
  const pool = getPool();
  validateSchedule({ startAt, endAt, recurrence, recurrenceInterval, recurrenceUntil, recurrenceTimeZone });

  const normalizedPersonIds = normalizePersonIds({ personIds, personId });

  if (tagId != null) {
    const ok = await pool.query('SELECT 1 FROM tags WHERE id = $1 AND calendar_id = $2;', [tagId, calendarId]);
    if (ok.rowCount === 0) {
      const err = new Error('invalid_tag');
      err.status = 400;
      throw err;
    }
  }

  await assertPersonsBelongToCalendar({ pool, calendarId, personIds: normalizedPersonIds });

  const recurrenceFreq = recurrence ?? null;

  return calendarTransaction(async pool => {
    const primaryPersonId = normalizedPersonIds[0] ?? null;
    const result = await pool.query(
      `
      INSERT INTO events (calendar_id, user_id, title, description, location, start_at, end_at, all_day, tag_id, person_id, recurrence_freq, recurrence_interval, recurrence_until, recurrence_time_zone)
      VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
      RETURNING id;
      `,
      [
        calendarId,
        createdByUserId ?? null,
        title,
        description ?? null,
        location ?? null,
        new Date(startAt).toISOString(),
        endAt ? new Date(endAt).toISOString() : null,
        Boolean(allDay),
        tagId ?? null,
        primaryPersonId,
        recurrenceFreq,
        recurrenceInterval,
        recurrenceUntil,
        recurrenceTimeZone,
      ]
    );

    const eventId = Number(result.rows[0].id);
    if (normalizedPersonIds.length > 0) {
      for (const pid of normalizedPersonIds) {
        await pool.query('INSERT INTO event_persons (event_id, person_id) VALUES ($1, $2) ON CONFLICT DO NOTHING;', [eventId, pid]);
      }
    }

    return getEventById({ pool, calendarId, id: eventId });
  });
}

async function patchEvent({ calendarId, userId, id, patch, expectedUpdatedAt }) {
  return calendarTransaction(async pool => {
    const row = await lockEvent(pool, calendarId, id, expectedUpdatedAt);
    if (!row) return null;
    const removing = patch.recurrence === null;
    const effective = {
      startAt: patch.startAt ?? new Date(row.start_at).toISOString(),
      endAt: patch.endAt === undefined ? row.end_at : patch.endAt,
      recurrence: patch.recurrence === undefined ? row.recurrence_freq : patch.recurrence,
      recurrenceInterval: patch.recurrenceInterval ?? (removing ? 1 : row.recurrence_interval),
      recurrenceUntil: patch.recurrenceUntil === undefined ? (removing ? null : row.recurrence_until) : patch.recurrenceUntil,
      recurrenceTimeZone: patch.recurrenceTimeZone === undefined ? (removing ? null : row.recurrence_time_zone) : patch.recurrenceTimeZone,
    };
    validateSchedule(effective);

    const personsProvided = patch.personIds !== undefined || patch.personId !== undefined;
    const normalizedPersonIds = personsProvided
      ? normalizePersonIds({ personIds: patch.personIds, personId: patch.personId })
      : null;

    const fields = [];
    const values = [];

    function add(field, value) {
      values.push(value);
      fields.push(`${field} = $${values.length}`);
    }

    if (patch.title !== undefined) add('title', patch.title);
    if (patch.description !== undefined) add('description', patch.description ?? null);
    if (patch.location !== undefined) add('location', patch.location ?? null);
    if (patch.startAt !== undefined) add('start_at', new Date(patch.startAt).toISOString());
    if (patch.endAt !== undefined) add('end_at', patch.endAt ? new Date(patch.endAt).toISOString() : null);
    if (patch.allDay !== undefined) add('all_day', Boolean(patch.allDay));
    if (patch.tagId !== undefined) {
      if (patch.tagId != null) {
        const ok = await pool.query('SELECT 1 FROM tags WHERE id = $1 AND calendar_id = $2;', [patch.tagId, calendarId]);
        if (ok.rowCount === 0) {
          const err = new Error('invalid_tag');
          err.status = 400;
          throw err;
        }
      }
      add('tag_id', patch.tagId ?? null);
    }

    if (personsProvided) {
      await assertPersonsBelongToCalendar({ pool, calendarId, personIds: normalizedPersonIds });
      add('person_id', (normalizedPersonIds && normalizedPersonIds[0]) ?? null);
    }
    if (patch.recurrence !== undefined) add('recurrence_freq', effective.recurrence);
    if (removing || patch.recurrenceInterval !== undefined) add('recurrence_interval', effective.recurrenceInterval);
    if (removing || patch.recurrenceUntil !== undefined) add('recurrence_until', effective.recurrenceUntil);
    if (removing || patch.recurrenceTimeZone !== undefined) add('recurrence_time_zone', effective.recurrenceTimeZone);

    if (fields.length === 0) {
      return getEventById({ pool, calendarId, id });
    }

    if (row.recurrence_freq && patch.startAt && Date.parse(patch.startAt) !== new Date(row.start_at).getTime()
        && effective.recurrence === row.recurrence_freq && effective.recurrenceTimeZone === row.recurrence_time_zone
        && effective.recurrenceInterval === row.recurrence_interval) {
      const original = { startAt: row.start_at, recurrence: { freq: row.recurrence_freq, timeZone: row.recurrence_time_zone } };
      const exceptions = await pool.query('DELETE FROM event_recurrence_exceptions WHERE calendar_id=$1 AND event_id=$2 RETURNING occurrence_start_at, replacement_event_id', [calendarId, id]);
      for (const exception of exceptions.rows) {
        const start = movedExceptionStart(original, patch.startAt, exception.occurrence_start_at);
        await pool.query('INSERT INTO event_recurrence_exceptions(calendar_id,event_id,occurrence_start_at,replacement_event_id) VALUES($1,$2,$3,$4)', [calendarId,id,start,exception.replacement_event_id]);
      }
    }
    fields.push("updated_at=GREATEST(clock_timestamp(), updated_at + interval '1 millisecond')");

    const result = await pool.query(
      `
      UPDATE events
      SET ${fields.join(', ')}
      WHERE id = $${values.length + 1} AND calendar_id = $${values.length + 2}
      RETURNING id;
      `,
      [...values, id, calendarId]
    );

    if (result.rowCount === 0) {
      return null;
    }

    const eventId = Number(result.rows[0].id);

    if (personsProvided) {
      await pool.query('DELETE FROM event_persons WHERE event_id = $1;', [eventId]);
      if (normalizedPersonIds && normalizedPersonIds.length > 0) {
        for (const pid of normalizedPersonIds) {
          await pool.query('INSERT INTO event_persons (event_id, person_id) VALUES ($1, $2) ON CONFLICT DO NOTHING;', [eventId, pid]);
        }
      }
    }

    return getEventById({ pool, calendarId, id: eventId });
  });
}

async function removeEvent({ calendarId, id, expectedUpdatedAt }) {
  return calendarTransaction(async pool => {
    if (!await lockEvent(pool, calendarId, id, expectedUpdatedAt)) return false;
    await pool.query(`DELETE FROM events WHERE calendar_id=$1 AND id IN (
      SELECT replacement_event_id FROM event_recurrence_exceptions WHERE calendar_id=$1 AND event_id=$2)`, [calendarId, id]);
    await pool.query('DELETE FROM events WHERE calendar_id=$1 AND id=$2', [calendarId, id]);
    return true;
  });
}

async function removeEventOccurrence({ calendarId, id, occurrenceStartAt, expectedUpdatedAt }) {
  if (!occurrenceStartAt || Number.isNaN(new Date(occurrenceStartAt).getTime())) {
    throw Object.assign(new Error('invalid_occurrence'), { status: 400 });
  }
  const instant = new Date(occurrenceStartAt);
  return calendarTransaction(async pool => {
    if (!await lockEvent(pool, calendarId, id, expectedUpdatedAt)) return false;
    const base = await getEventById({ pool, calendarId, id });
    if (!base.recurrence || !expandRecurringEvent(base, instant, instant).some(e => e.startAt === instant.toISOString())) {
      throw Object.assign(new Error('invalid_occurrence'), { status: 400 });
    }
    const existing = await pool.query('SELECT replacement_event_id FROM event_recurrence_exceptions WHERE calendar_id=$1 AND event_id=$2 AND occurrence_start_at=$3', [calendarId, id, instant]);
    if (expectedUpdatedAt && existing.rowCount) throw changedEvent();
    if (existing.rows[0]?.replacement_event_id) {
      await pool.query('DELETE FROM events WHERE id=$1 AND calendar_id=$2', [existing.rows[0].replacement_event_id, calendarId]);
    }
    await pool.query(`INSERT INTO event_recurrence_exceptions(calendar_id,event_id,occurrence_start_at,replacement_event_id)
      VALUES($1,$2,$3,NULL) ON CONFLICT(event_id,occurrence_start_at)
      DO UPDATE SET replacement_event_id=NULL, updated_at=NOW()`, [calendarId, id, instant]);
    await touchSeries(pool, calendarId, id);
    return true;
  });
}

module.exports = { listEventsBetween, insertEvent, patchEvent, patchEventOccurrence, removeEventOccurrence, removeEvent };

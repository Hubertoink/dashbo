const { z } = require('zod');
const {
  listEventsBetween,
  insertEvent,
  patchEvent,
  patchEventOccurrence,
  removeEventOccurrence,
  removeEvent,
} = require('../services/eventsService');

const { listOutlookEventsBetweenForCalendarAdmins } = require('../services/outlookService');
const { triggerCalendarSync } = require('../services/calendarProviderSyncService');

const idSchema = z.coerce.number().int().positive();

async function listEvents(req, res) {
  const userId = Number(req.ctx?.userId ?? req.auth?.sub);
  const calendarId = Number(req.ctx?.calendarId);
  if (!Number.isFinite(calendarId) || calendarId <= 0) {
    return res.status(400).json({ error: 'missing_calendar' });
  }
  const from = req.query.from ? new Date(String(req.query.from)) : null;
  const to = req.query.to ? new Date(String(req.query.to)) : null;

  if ((from && Number.isNaN(from.getTime())) || (to && Number.isNaN(to.getTime()))) {
    return res.status(400).json({ error: 'invalid_query' });
  }

  const effectiveFrom = from || new Date(Date.now() - 7 * 24 * 3600 * 1000);
  const effectiveTo = to || new Date(Date.now() + 30 * 24 * 3600 * 1000);

  try {
    const [rows, outlook] = await Promise.all([
      listEventsBetween({ calendarId, from, to }),
      listOutlookEventsBetweenForCalendarAdmins({
        calendarId,
        fallbackUserId: userId,
        from: effectiveFrom,
        to: effectiveTo,
      }),
    ]);

    const merged = [...rows, ...outlook];
    merged.sort((a, b) => new Date(a.startAt).getTime() - new Date(b.startAt).getTime());

    res.json(merged);
  } catch (e) {
    // Express 4 does not reliably handle rejected promises from async handlers.
    // Never let this bubble up and crash the process.
    console.error('[events] listEvents failed', e);
    res.status(500).json({ error: 'internal_error' });
  }
}

async function createEvent(req, res) {
  const userId = Number(req.ctx?.userId ?? req.auth?.sub);
  const calendarId = Number(req.ctx?.calendarId);
  if (!Number.isFinite(calendarId) || calendarId <= 0) {
    return res.status(400).json({ error: 'missing_calendar' });
  }
  const body = req.validatedBody;
  try {
    const created = await insertEvent({ calendarId, createdByUserId: userId, ...body });
    triggerCalendarSync({ calendarId });
    res.status(201).json(created);
  } catch (e) {
    const status = Number(e?.status || 500);
    const message = e?.message ? String(e.message) : 'internal_error';
    const httpStatus = status >= 400 && status < 600 ? status : 500;
    res.status(httpStatus).json({ error: message });
  }
}

async function updateEvent(req, res) {
  const parsedId = idSchema.safeParse(req.params.id);
  if (!parsedId.success) return res.status(400).json({ error: 'invalid_id' });

  const userId = Number(req.ctx?.userId ?? req.auth?.sub);
  const calendarId = Number(req.ctx?.calendarId);
  if (!Number.isFinite(calendarId) || calendarId <= 0) {
    return res.status(400).json({ error: 'missing_calendar' });
  }

  try {
    const body = req.validatedBody || {};
    const scope = body.scope === 'occurrence' ? 'occurrence' : 'series';
    const occurrenceStartAt = body.occurrenceStartAt ? new Date(String(body.occurrenceStartAt)) : null;

    // Strip meta fields from the patch payload.
    const { scope: _scope, occurrenceStartAt: _occurrenceStartAt, expectedUpdatedAt, ...patch } = body;

    const updated =
      scope === 'occurrence'
        ? await patchEventOccurrence({
            calendarId,
            userId,
            id: parsedId.data,
            occurrenceStartAt,
            expectedUpdatedAt,
            patch,
          })
        : await patchEvent({ calendarId, userId, id: parsedId.data, patch, expectedUpdatedAt });
    if (!updated) return res.status(404).json({ error: 'not_found' });
    triggerCalendarSync({ calendarId });
    res.json(updated);
  } catch (e) {
    const status = Number(e?.status || 500);
    const message = e?.message ? String(e.message) : 'internal_error';
    const httpStatus = status >= 400 && status < 600 ? status : 500;
    res.status(httpStatus).json({ error: message });
  }
}

async function deleteEvent(req, res) {
  const parsedId = idSchema.safeParse(req.params.id);
  if (!parsedId.success) return res.status(400).json({ error: 'invalid_id' });

  const calendarId = Number(req.ctx?.calendarId);
  if (!Number.isFinite(calendarId) || calendarId <= 0) {
    return res.status(400).json({ error: 'missing_calendar' });
  }

  const scope = req.query?.scope === 'occurrence' ? 'occurrence' : 'series';
  const occurrenceStartAt = req.query?.occurrenceStartAt ? new Date(String(req.query.occurrenceStartAt)) : null;

  try {
    const expectedUpdatedAt = req.query.expectedUpdatedAt;
    const ok = scope === 'occurrence'
      ? await removeEventOccurrence({ calendarId, id: parsedId.data, occurrenceStartAt, expectedUpdatedAt })
      : await removeEvent({ calendarId, id: parsedId.data, expectedUpdatedAt });
    if (!ok) return res.status(404).json({ error: 'not_found' });
    triggerCalendarSync({ calendarId });
    res.status(204).end();
  } catch (e) {
    res.status(e.status || 500).json({ error: e.status ? e.message : 'internal_error' });
  }
}

module.exports = { listEvents, createEvent, updateEvent, deleteEvent };

import { createEvent, fetchEvents, listPersons, listTags, type EventDto } from './api';
import { defaultFamilyCalendar } from './defaultCalendar';
import { desktopRequest, isDesktop } from './desktop';

type VoiceEvent = {
  title: string; date: string; time: string | null; endTime: string | null; allDay: boolean;
  endDate?: string | null;
  recurrence?: {freq: 'weekly' | 'monthly'; interval: number; until: string | null} | null;
  location: string | null; personNames: string[]; category: string | null;
};

export async function voiceCalendarCatalog() {
  try {
    const calendarId = await defaultFamilyCalendar();
    const [persons, tags] = await Promise.all([listPersons(calendarId), listTags(calendarId)]);
    return {calendarId, persons: persons.map(p => p.name), categories: tags.map(t => t.name)};
  } catch {
    // Music and day queries also work if the calendar's labels are temporarily unavailable.
    return null;
  }
}

function labelId(name: string, rows: {id: number; name: string}[], kind: string) {
  const normalize = (s: string) => s.normalize('NFKC').trim().replace(/\s+/gu, ' ').toLocaleLowerCase('de');
  const matches = rows.filter(row => normalize(row.name) === normalize(name));
  if (matches.length !== 1) {
    throw new Error(matches.length ? `${kind} „${name}“ ist im Kalender mehrdeutig.` : `${kind} „${name}“ ist in diesem Kalender nicht vorhanden.`);
  }
  return matches[0].id;
}

const dayFormat = new Intl.DateTimeFormat('de-DE', {day: 'numeric', month: 'long'});

export function localDay(value: string) {
  if (typeof value !== 'string' || !/^\d{4}-\d{2}-\d{2}$/.test(value)) throw new Error('Das Datum muss im Format JJJJ-MM-TT angegeben werden.');
  const day = new Date(value + 'T00:00:00');
  const [year, month, date] = value.split('-').map(Number);
  if (year < 1 || day.getFullYear() !== year || day.getMonth() + 1 !== month || day.getDate() !== date) throw new Error('Dieses Datum existiert nicht.');
  return day;
}

function localTime(day: Date, value: string | null) {
  if (typeof value !== 'string' || !/^([01]\d|2[0-3]):[0-5]\d$/.test(value)) throw new Error('Die Uhrzeit muss im 24-Stunden-Format HH:MM angegeben werden.');
  const [hours, minutes] = value.split(':').map(Number);
  const instant = new Date(day);
  instant.setHours(hours, minutes, 0, 0);
  if (instant.getHours() !== hours || instant.getMinutes() !== minutes) throw new Error('Diese Ortszeit existiert wegen der Zeitumstellung nicht.');
  return instant;
}

function localEndTime(day: Date, value: string, start: Date, explicitEndDate: boolean) {
  if (value === '24:00' || (value === '00:00' && !explicitEndDate && start > day)) {
    const nextDay = new Date(day);
    nextDay.setDate(nextDay.getDate() + 1);
    return localTime(nextDay, '00:00');
  }
  return localTime(day, value);
}

export function dayEnd(day: Date) {
  const end = new Date(day);
  end.setDate(day.getDate() + 1);
  end.setHours(0, 0, 0, 0);
  end.setMilliseconds(-1);
  return end;
}

function recurrenceFields(rule: VoiceEvent['recurrence'], start: Date) {
  if (rule == null) return {};
  if ((rule.freq !== 'weekly' && rule.freq !== 'monthly') || !Number.isSafeInteger(rule.interval) || rule.interval < 1) {
    throw new Error('Das Wiederholungsmuster ist ungültig.');
  }
  const until = rule.until === null ? null : dayEnd(localDay(rule.until));
  if (until && until < start) throw new Error('Das Serienende liegt vor dem ersten Termin.');
  const recurrenceTimeZone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  if (!recurrenceTimeZone) throw new Error('Die Ortszeitzone für die Terminserie ist unbekannt.');
  return {recurrence: rule.freq, recurrenceInterval: rule.interval, recurrenceUntil: until?.toISOString() ?? null, recurrenceTimeZone};
}

function createdMessage(saved: EventDto) {
  const start = new Date(saved.startAt);
  const end = saved.endAt ? new Date(saved.endAt) : null;
  const multiDay = end !== null && start.toDateString() !== end.toDateString();
  if (!multiDay && !saved.allDay && !saved.recurrence) return 'Termin ist angelegt.';
  const date = (d: Date) => d.toLocaleDateString('de-DE', {day:'numeric', month:'long', year:'numeric'});
  const when = (d: Date) => date(d) + (saved.allDay ? '' : ' um ' + clock(d));
  let span = multiDay ? 'vom ' + when(start) + ' bis zum ' + when(end!) : 'am ' + when(start);
  if (!multiDay && end && !saved.allDay) span += ' bis ' + clock(end);
  if (saved.allDay) span += ' ganztägig';
  const first = '„' + saved.title + '“ ist ' + span + ' eingetragen.';
  if (!saved.recurrence) return first;
  const {freq, interval, until} = saved.recurrence;
  const repeat = interval === 1 ? (freq === 'weekly' ? 'wöchentlich' : 'monatlich')
    : 'alle ' + interval + (freq === 'weekly' ? ' Wochen' : ' Monate');
  return first + ' Der Termin wiederholt sich ' + repeat + (until ? ' bis einschließlich ' + date(new Date(until)) : '') + '.';
}

function relativeDay(day: Date, now: Date) {
  const midnight = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  for (const [offset, label] of [[0, 'Heute'], [1, 'Morgen'], [2, 'Übermorgen'], [-1, 'Gestern']] as const) {
    const neighbor = new Date(midnight);
    neighbor.setDate(midnight.getDate() + offset);
    if (day.toDateString() === neighbor.toDateString()) return label;
  }
  return 'Am ' + dayFormat.format(day) + (day.getFullYear() === now.getFullYear() ? '' : ' ' + day.getFullYear());
}

function clock(start: Date) {
  const minutes = start.getMinutes();
  return start.getHours() + (minutes ? ':' + String(minutes).padStart(2, '0') : '') + ' Uhr';
}

export async function voiceEvents(from: Date, to: Date, options?: {fresh?: boolean}) {
  const events = await fetchEvents(from, to, options);
  if (isDesktop()) {
    // The dashboard can still show local events when the linked Web calendar fails.
    // A spoken "first" or "free" needs the full calendar.
    const link = await desktopRequest<{linked: boolean; needsLogin?: boolean; error?: string | null}>('/outlook/dashbohub');
    if (link?.linked && (link.needsLogin || link.error)) {
      throw new Error('Ich kann den Familien-Webkalender gerade nicht vollständig lesen.');
    }
  }
  return events;
}

function dayItem(event: EventDto, day: Date) {
  const start = new Date(event.startAt);
  if (event.allDay) return 'ganztägig ' + event.title.trim();
  if (start < day) return event.title.trim() + ' (läuft bereits)';
  return 'um ' + clock(start) + ' ' + event.title.trim();
}

export async function readVoiceDay(date: string, now = new Date()): Promise<string> {
  const day = localDay(date);
  const end = dayEnd(day);
  const items = (await voiceEvents(day, end)).filter(event => {
    const start = Date.parse(event.startAt);
    const until = event.endAt ? Date.parse(event.endAt) : start;
    return start <= +end && (start >= +day || until > +day);
  }).sort((a, b) => Number(b.allDay) - Number(a.allDay) || Date.parse(a.startAt) - Date.parse(b.startAt));
  const when = relativeDay(day, now);
  if (!items.length) return when + ' ist dein Kalender frei.';
  const first = items.slice(0, 2).map(event => dayItem(event, day)).join(' und ');
  const rest = items.length - 2;
  const more = rest === 1 ? ' Ein weiterer Termin folgt.' : rest > 1 ? ' ' + rest + ' weitere Termine folgen.' : '';
  return when + ' hast du ' + first + '.' + more;
}

export async function readNextVoiceEvent(now = new Date()): Promise<string> {
  // Use one range across midnight. Calendar providers expand their own recurrence exceptions.
  const end = new Date(now);
  end.setFullYear(end.getFullYear() + 1);
  const future = (await voiceEvents(now, end)).map(event => {
    const start = new Date(event.startAt);
    if (event.allDay) start.setHours(0, 0, 0, 0);
    return {event, start};
  }).filter(({start}) => +start >= +now && +start < +end)
    .sort((a, b) => +a.start - +b.start || a.event.title.localeCompare(b.event.title, 'de'));
  if (!future.length) return 'Für die nächsten zwölf Monate finde ich keinen weiteren Termin.';
  const {event: next, start} = future[0];
  const day = relativeDay(start, now);
  const when = day[0].toLocaleLowerCase('de') + day.slice(1);
  return 'Dein nächster Termin ist ' + next.title.trim() + ', ' + when +
    (next.allDay ? ' ganztägig.' : ' um ' + clock(start) + '.');
}

export async function createVoiceEvent(args: VoiceEvent, expectedCalendar?: number | null): Promise<string> {
  const save = await prepareVoiceEvent(args, expectedCalendar);
  return save();
}

export async function createVoiceEvents(events: VoiceEvent[], expectedCalendar?: number | null, active = () => true) {
  if (!Array.isArray(events) || events.length < 2) throw new Error('Die Terminliste ist unvollständig.');
  const calendar = expectedCalendar === undefined ? await defaultFamilyCalendar() : expectedCalendar;
  const saves = [];
  for (const event of events) saves.push(await prepareVoiceEvent(event, calendar));
  const results: string[] = [];
  for (const save of saves) {
    if (!active()) throw new Error('Sprachauftrag beendet.');
    try { results.push(await save()); }
    catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      throw new Error(results.length + ' von ' + events.length + ' Terminen bestätigt. Bitte „' +
        events[results.length].title + '“ im Kalender prüfen. Weitere Einträge gestoppt. ' + reason);
    }
  }
  return results.length + ' Termine eingetragen. ' + results.join(' ');
}

async function prepareVoiceEvent(args: VoiceEvent, expectedCalendar?: number | null) {
  if (typeof args.title !== 'string' || !args.title.trim()) throw new Error('Der Titel des Termins fehlt.');
  if (typeof args.allDay !== 'boolean') throw new Error('Die Ganztagsangabe fehlt.');
  if (args.location != null && typeof args.location !== 'string') throw new Error('Der Ort muss als Text angegeben werden.');
  if (args.allDay && (args.time != null || args.endTime != null)) throw new Error('Für einen ganztägigen Termin müssen die Uhrzeiten leer bleiben.');
  const day = localDay(args.date);
  const lastDay = args.endDate == null ? day : localDay(args.endDate);
  if (lastDay < day) throw new Error('Das Enddatum liegt vor dem Beginn.');
  if (!args.allDay && lastDay > day && args.endTime == null) throw new Error('Für einen mehrtägigen Termin mit Uhrzeit fehlt die Endzeit.');
  const start = args.allDay ? day : localTime(day, args.time);
  const end = args.allDay ? dayEnd(lastDay) : args.endTime == null ? null : localEndTime(lastDay, args.endTime, start, args.endDate != null);
  if (end && +end <= +start) throw new Error('Die Endzeit muss nach der Startzeit liegen.');
  const rule = recurrenceFields(args.recurrence, start);
  const calendar = await defaultFamilyCalendar();
  if (expectedCalendar !== undefined && expectedCalendar !== calendar) {
    throw new Error('Der Zielkalender hat sich geändert. Bitte den Sprachauftrag für den aktuellen Kalender wiederholen.');
  }
  const names = args.personNames;
  if (!Array.isArray(names) || names.some(name => typeof name !== 'string' || !name.trim()) ||
    (args.category !== null && (typeof args.category !== 'string' || !args.category.trim()))) {
    throw new Error('Die Personen- oder Kategorieangabe ist ungültig.');
  }
  // Resolve names against the current destination. Numeric IDs from another calendar can overlap.
  const [persons, tags] = await Promise.all([names.length ? listPersons(calendar) : [], args.category ? listTags(calendar) : []]);
  const personIds = [...new Set(names.map(name => labelId(name, persons, 'Person')))];
  const tagId = args.category ? labelId(args.category, tags, 'Kategorie') : null;
  return async () => {
    const saved = await createEvent({
      title: args.title.trim(), location: args.location?.trim() || null, allDay: args.allDay,
      tagId, personIds: personIds.length ? personIds : null,
      startAt: start.toISOString(), endAt: end?.toISOString() ?? null, ...rule
    }, calendar);
    if (!Number.isSafeInteger(saved?.id) || saved.id < 1) {
      throw new Error('Der Kalender hat die Termindaten nicht vollständig bestätigt. Bitte erst im Kalender prüfen, bevor du den Termin erneut anlegst.');
    }
    window.dispatchEvent(new Event('dashbo:calendar-created'));
    if (saved.title !== args.title.trim() || saved.allDay !== args.allDay || Date.parse(saved.startAt) !== +start
      || (end ? Date.parse(saved.endAt ?? '') !== +end : saved.endAt != null)
      || (rule.recurrence ? saved.recurrence?.freq !== rule.recurrence || saved.recurrence.interval !== rule.recurrenceInterval
        || saved.recurrence.timeZone !== rule.recurrenceTimeZone
        || (rule.recurrenceUntil ? Date.parse(saved.recurrence.until ?? '') !== Date.parse(rule.recurrenceUntil) : saved.recurrence.until != null)
        : saved.recurrence != null)) {
      throw new Error('Der Kalender hat den Eintrag gespeichert, aber die gewünschten Termindaten nicht bestätigt. Bitte im Kalender prüfen.');
    }
    const savedPeople = saved.persons?.length ? saved.persons : saved.person ? [saved.person] : [];
    if (personIds.some(id => !savedPeople.some(p => p.id === id)) || (tagId !== null && saved.tag?.id !== tagId)) {
      throw new Error('Der Termin wurde angelegt. Bitte die Zuordnung von Personen und Kategorie im Kalender prüfen.');
    }
    return createdMessage(saved);
  };
}

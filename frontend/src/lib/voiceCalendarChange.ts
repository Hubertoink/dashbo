import { deleteEvent, getStoredToken, updateEvent, type EventDto } from './api';
import { isDesktop } from './desktop';
import { dayEnd, localDay, voiceEvents } from './voiceCalendar';

type Scope = 'occurrence' | 'series';
export type CalendarChangeArgs = {
  operation: 'move' | 'delete'; title: string; date: string | null; time: string | null;
  newDate: string | null; newTime: string | null; scope: Scope | null;
};
type Choice = {id:string; label:string};
type Choose = {kind:'choose'; message:string; choices:Choice[]};
type Confirm = {kind:'confirm'; message:string};
export type CalendarChangeStep = Choose | Confirm | {kind:'done'; message:string};

type Search = {args:CalendarChangeArgs; token:string; zone:string};
type Shift = {startAt:string; endAt:string|null; selectedStart:string};
type Proposed = {search:Search; event:EventDto; scope:Scope; shift?:Shift};
const choices = new WeakMap<Choose, (id:string) => Promise<CalendarChangeStep>>();
const confirmations = new WeakMap<Confirm, Proposed>();
const done = (message:string): CalendarChangeStep => ({kind:'done',message});
const stale = 'Der Termin oder Kalender hat sich geändert. Bitte suche den Termin erneut.';

function normalize(text:string) {
  return text.normalize('NFKC').toLocaleLowerCase('de').replace(/[^\p{L}\p{N}]+/gu,' ').trim();
}

function validate(args:CalendarChangeArgs) {
  if (!args || !['move','delete'].includes(args.operation) || typeof args.title !== 'string' || !normalize(args.title)) {
    throw new Error('Welchen Termin meinst du?');
  }
  for (const date of [args.date,args.newDate]) if (date != null) localDay(date);
  for (const time of [args.time,args.newTime]) {
    if (time != null && (typeof time !== 'string' || !/^([01]\d|2[0-3]):[0-5]\d$/.test(time))) throw new Error('Die Uhrzeit ist ungültig.');
  }
  if (args.scope != null && args.scope !== 'series' && args.scope !== 'occurrence') throw new Error('Welchen Teil der Serie meinst du?');
  if (args.operation === 'move' && !args.newDate && !args.newTime) throw new Error('Wohin soll der Termin verschoben werden?');
  if (args.operation === 'delete' && (args.newDate || args.newTime)) throw new Error('Der Löschauftrag enthält auch ein Verschiebeziel.');
}

function when(iso:string, allDay:boolean, zone:string) {
  const date = new Date(iso);
  const day = date.toLocaleDateString('de-DE',{day:'numeric',month:'long',year:'numeric',timeZone:zone});
  return day + (allDay ? ' ganztägig' : ' um ' + date.toLocaleTimeString('de-DE',{hour:'2-digit',minute:'2-digit',timeZone:zone}) + ' Uhr');
}

function identity(e:EventDto, series = false) {
  return JSON.stringify([e.source || 'dashbo',e.webCalendarId ?? null,e.id, series ? null : e.occurrenceId]);
}

function displayZone(e:EventDto, search:Search) {
  return e.allDay && e.recurrence?.timeZone ? e.recurrence.timeZone : search.zone;
}

function seriesDetails(e:EventDto, search:Search) {
  const rule = e.recurrence!;
  const cadence = rule.interval === 1 ? (rule.freq === 'weekly' ? 'wöchentlich' : 'monatlich')
    : 'alle ' + rule.interval + (rule.freq === 'weekly' ? ' Wochen' : ' Monate');
  const start = e.seriesStartAt ? ', ab ' + when(e.seriesStartAt,e.allDay,displayZone(e,search)) : '';
  const end = rule.until ? ', bis einschließlich ' + new Date(rule.until).toLocaleDateString('de-DE',{timeZone:rule.timeZone || 'UTC'}) : ', ohne Enddatum';
  return cadence + start + end;
}

function label(e:EventDto, search:Search) {
  const persons = e.persons?.length ? e.persons : e.person ? [e.person] : [];
  const source = e.source === 'outlook' ? 'Outlook' : e.source === 'web' ? 'Familien-Webkalender' : isDesktop() ? 'Lokaler Kalender' : 'Familienkalender';
  return [e.title,when(e.startAt,e.allDay,displayZone(e,search)),e.location,persons.map(p=>p.name).join(', '),e.tag?.name,source].filter(Boolean).join(' · ');
}

function offer(message:string, options:Choice[], callback:(id:string)=>Promise<CalendarChangeStep>):Choose {
  const step = {kind:'choose' as const,message,choices:options};
  choices.set(step,callback);
  return step;
}

function offerScope(callback:(scope:Scope)=>Promise<CalendarChangeStep>) {
  return offer('Meinst du nur diesen Termin oder die ganze Serie?',[
    {id:'occurrence',label:'Nur diesen Termin'},{id:'series',label:'Die ganze Serie'}
  ], id=>callback(id==='series' ? 'series' : 'occurrence'));
}

async function targetShift(search:Search, e:EventDto, scope:Scope):Promise<Shift> {
  const {Temporal} = await import('@js-temporal/polyfill');
  const {newDate,newTime} = search.args;
  if (e.allDay && newTime) throw new Error('Dieser Termin ist ganztägig. Bitte nenne ein neues Datum ohne Uhrzeit.');
  const zone = displayZone(e,search);
  const start = Temporal.Instant.from(e.startAt);
  const selected = start.toZonedDateTimeISO(zone).toPlainDateTime();
  const date = newDate ? Temporal.PlainDate.from(newDate) : selected.toPlainDate();
  const targetWall = date.toPlainDateTime(newTime ? Temporal.PlainTime.from(newTime) : selected.toPlainTime());
  if (selected.equals(targetWall)) throw new Error('Der Termin liegt bereits am gewünschten Zeitpunkt.');
  try {
    const target = targetWall.toZonedDateTime(zone,{disambiguation:'reject'}).toInstant();
    const wholeSeries = scope === 'series' && !!e.recurrence;
    if (wholeSeries && (!e.seriesStartAt || !('seriesEndAt' in e))) {
      throw new Error('Der Kalender liefert den Serienbeginn nicht. Bitte aktualisiere den Kalenderdienst oder ändere nur diesen Termin.');
    }
    const anchor = wholeSeries ? e.seriesStartAt! : e.startAt;
    const oldEnd = wholeSeries ? e.seriesEndAt : e.endAt;
    const ruleZone = wholeSeries ? (e.recurrence!.timeZone || 'UTC') : zone;
    const wall = (instant:typeof start) => instant.toZonedDateTimeISO(ruleZone).toPlainDateTime();
    const master = wall(Temporal.Instant.from(anchor));
    const previous = wall(start);
    const desired = wall(target);
    let newMaster = master.add(previous.until(desired,{largestUnit:'days'}));
    if (wholeSeries && e.recurrence!.freq === 'monthly') {
      // The February occurrence of a January 31 series can be February 28.
      // Recover its ordinal, then choose an anchor which actually yields the requested day.
      const months = (previous.year-master.year)*12 + previous.month-master.month;
      const month = desired.with({day:1}).subtract({months});
      const day = desired.day === desired.daysInMonth
        ? Math.min(month.daysInMonth,Math.max(desired.day,master.day)) : desired.day;
      if (months<0 || months % e.recurrence!.interval !== 0 || !master.add({months}).toPlainDate().equals(previous.toPlainDate())
        || day>month.daysInMonth) throw new Error('Das Monatsmuster ist mehrdeutig. Bitte ändere die Serie ausgehend von ihrem ersten Termin.');
      newMaster = month.with({day});
      if (!newMaster.add({months}).equals(desired)) throw new Error('Dieses Ziel passt nicht zum Monatsmuster. Bitte nenne den neuen ersten Termin der Serie.');
    }
    const toInstant = (value:typeof master) => value.toZonedDateTime(ruleZone,{disambiguation:'reject'}).toInstant();
    const newStart = wholeSeries ? toInstant(newMaster) : target;
    let newEnd = null;
    if (oldEnd) {
      // Calendar days retain their local endpoints through a time change. Timed
      // individual appointments retain their elapsed duration.
      newEnd = wholeSeries || e.allDay ? toInstant(newMaster.add(master.until(wall(Temporal.Instant.from(oldEnd)),{largestUnit:'days'})))
        : target.add({milliseconds:Date.parse(oldEnd)-Date.parse(e.startAt)});
      if (Temporal.Instant.compare(newEnd,newStart) <= 0) throw new Error('Der verschobene Termin hätte kein gültiges Ende.');
    }
    const until = wholeSeries && e.recurrence!.until;
    if (until && (target.epochMilliseconds > Date.parse(until) || newStart.epochMilliseconds > Date.parse(until))) {
      throw new Error('Das Verschiebeziel liegt nach dem Serienende.');
    }
    const iso = (instant:typeof start) => new Date(instant.epochMilliseconds).toISOString();
    return {startAt:iso(newStart),endAt:newEnd ? iso(newEnd) : null,selectedStart:iso(target)};
  } catch (error) {
    if (error instanceof RangeError) throw new Error('Dieser Zeitpunkt ist in der Kalenderzeitzone nicht eindeutig oder existiert nicht.');
    throw error;
  }
}

async function prepareTarget(search:Search, event:EventDto, scope:Scope|null):Promise<CalendarChangeStep> {
  if (getStoredToken() !== search.token) return done(stale);
  if (event.source === 'outlook') return done('Dieser Outlook-Termin ist schreibgeschützt.');
  if (!Number.isSafeInteger(event.id) || event.id < 1 || !event.occurrenceId || !Number.isFinite(Date.parse(event.updatedAt))
    || (event.source === 'web' && !(event.webCalendarId && event.webCalendarId > 0))) {
    return done('Dieser Kalender bestätigt die Identität und den Änderungsstand des Termins nicht.');
  }
  if (event.recurrence && !scope) {
    return offerScope(selected=>prepareTarget(search,event,selected));
  }
  const effective = event.recurrence ? scope! : 'occurrence';
  const whole = effective === 'series';
  const zone = displayZone(event,search);
  const target = whole ? 'die ganze Serie „' + event.title + '“' : '„' + event.title + '“ am ' + when(event.startAt,event.allDay,zone);
  const proposed:Proposed = {search,event,scope:effective};
  let message:string;
  if (search.args.operation === 'move') {
    proposed.shift = await targetShift(search,event,effective);
    if (whole) {
      const ruleEnd = event.recurrence?.until;
      const until = ruleEnd ? ' Das Serienende bleibt am ' + new Date(ruleEnd).toLocaleDateString('de-DE',{timeZone:event.recurrence?.timeZone || 'UTC'}) + '.' : '';
      message = 'Soll ich ' + target + ' verschieben? Der erste Termin wäre am ' + when(proposed.shift.startAt,event.allDay,zone) + '.' + until;
    } else {
      message = 'Soll ich ' + target + ' auf den ' + when(proposed.shift.selectedStart,event.allDay,zone) + ' verschieben?';
    }
  } else {
    message = 'Soll ich ' + target + (whole ? ' löschen? Sie läuft ' + seriesDetails(event,search) + '.' : ' löschen?');
  }
  const step:Confirm = {kind:'confirm',message};
  confirmations.set(step,proposed);
  return step;
}

function selectTarget(groups:EventDto[][], describe:(group:EventDto[])=>string, pick:(group:EventDto[])=>Promise<CalendarChangeStep>, page=0):CalendarChangeStep {
  const visible = groups.slice(page,page+4);
  const options = visible.map((g,i)=>({id:String(page+i+1),label:describe(g)}));
  if (page+4 < groups.length) options.push({id:'more',label:'Weitere Treffer'});
  return offer('Welchen Termin meinst du?',options,async id=>{
    if (id === 'more') return selectTarget(groups,describe,pick,page+4);
    const group = groups[Number(id)-1];
    if (groups.some(other=>other!==group && describe(other)===describe(group))) {
      return done('Diese Termine haben dieselben Angaben. Bitte wähle den Termin direkt im Kalender.');
    }
    return pick(group);
  });
}

async function selectGroup(search:Search, group:EventDto[]):Promise<CalendarChangeStep> {
  const first = group[0];
  if (group.length===1 || search.args.scope==='series') return prepareTarget(search,first,search.args.scope);
  return offerScope(async id=> id==='series' ? prepareTarget(search,first,'series')
    : selectTarget(group.map(e=>[e]),([e])=>label(e,search),([e])=>prepareTarget(search,e,'occurrence')));
}

export async function prepareCalendarChange(args:CalendarChangeArgs):Promise<CalendarChangeStep> {
  validate(args);
  const token = getStoredToken();
  if (!token) throw new Error('Bitte melde dich am Kalender an.');
  const search = {args:{...args},token,zone:Intl.DateTimeFormat().resolvedOptions().timeZone};
  const from = args.date ? localDay(args.date) : new Date();
  from.setHours(0,0,0,0);
  const to = dayEnd(from);
  if (!args.date) to.setFullYear(to.getFullYear()+1);
  const query = normalize(args.title);
  const seen = new Set<string>();
  const events = await voiceEvents(from,to,{fresh:true});
  if (getStoredToken() !== token) return done(stale);
  const matches = events.filter(e=>{
    if (args.scope === 'series' && !e.recurrence) return false;
    if (!e.title || !(' '+normalize(e.title)+' ').includes(' '+query+' ')) return false;
    const start = new Date(e.startAt);
    if (!(+start <= +to && (+start >= +from || (e.endAt && Date.parse(e.endAt) > +from)))) return false;
    return !args.time || (!e.allDay && start.toLocaleTimeString('de-DE',{hour:'2-digit',minute:'2-digit',timeZone:search.zone}) === args.time);
  }).sort((a,b)=>Date.parse(a.startAt)-Date.parse(b.startAt)).filter(e=>{
    const id = identity(e);
    if (seen.has(id)) return false;
    seen.add(id); return true;
  });
  if (!matches.length) return done(args.date ? 'An diesem Tag finde ich keinen passenden Termin.' : 'In den nächsten zwölf Monaten finde ich keinen passenden Termin.');
  const byGroup = new Map<string,EventDto[]>();
  for (const e of matches) {
    const groupSeries = !!e.recurrence && (args.scope==='series' || (!args.date && !args.scope));
    const key = identity(e,groupSeries);
    const group = byGroup.get(key);
    if (group) group.push(e); else byGroup.set(key,[e]);
  }
  const groups = [...byGroup.values()];
  if (groups.length===1) return selectGroup(search,groups[0]);
  return selectTarget(groups,([e])=>e.recurrence && !args.date && args.scope!=='occurrence'
    ? label(e,search) + ' · Serie ' + seriesDetails(e,search) : label(e,search),group=>selectGroup(search,group));
}

export async function chooseCalendarChange(pending:Choose, choiceId:string):Promise<CalendarChangeStep> {
  const choose = choices.get(pending);
  if (!choose || !pending.choices.some(c=>c.id===choiceId)) throw new Error('Diese Terminauswahl ist ungültig.');
  choices.delete(pending);
  return choose(choiceId);
}

function snapshot(e:EventDto) {
  return JSON.stringify([identity(e),e.updatedAt,e.title,e.startAt,e.endAt,e.allDay,e.location,e.description,
    e.seriesStartAt,e.seriesEndAt,e.recurrence?.freq,e.recurrence?.interval,e.recurrence?.until,e.recurrence?.timeZone,
    e.tag?.id,e.person?.id,e.persons?.map(p=>p.id).sort((a,b)=>a-b)]);
}

export async function applyCalendarChange(pending:Confirm):Promise<string> {
  const proposal = confirmations.get(pending);
  if (!proposal) throw new Error('Für diese Aktion fehlt eine aktuelle Bestätigung.');
  confirmations.delete(pending);
  const {event,scope,shift,search} = proposal;
  if (getStoredToken() !== search.token) throw new Error(stale);
  const start = new Date(event.startAt);
  const rows = await voiceEvents(start,new Date(+start+1000),{fresh:true});
  const fresh = rows.find(row=>identity(row)===identity(event));
  if (!fresh || snapshot(fresh)!==snapshot(event) || getStoredToken() !== search.token) throw new Error(stale);
  const options = {expectedUpdatedAt:fresh.updatedAt, ...(fresh.recurrence ? {
    scope,...(scope==='occurrence' ? {occurrenceStartAt:fresh.startAt} : {})
  } : {})};
  const whole = scope === 'series';
  try {
    if (shift) {
      const saved = await updateEvent(fresh,{...options,startAt:shift.startAt,endAt:shift.endAt});
      window.dispatchEvent(new Event('dashbo:calendar-created'));
      if (!Number.isSafeInteger(saved?.id) || saved.id < 1 || saved.title !== fresh.title || saved.allDay !== fresh.allDay ||
        (!fresh.recurrence || whole ? saved.id !== fresh.id : saved.recurrence != null)
        || Date.parse(saved.startAt)!==Date.parse(shift.startAt)
        || (shift.endAt ? Date.parse(saved.endAt ?? '')!==Date.parse(shift.endAt) : saved.endAt!=null)
        || (whole && (saved.recurrence?.freq !== fresh.recurrence?.freq || saved.recurrence?.interval !== fresh.recurrence?.interval
          || saved.recurrence?.until !== fresh.recurrence?.until || saved.recurrence?.timeZone !== fresh.recurrence?.timeZone))) {
        throw new Error('Der Kalender hat die Verschiebung nicht vollständig bestätigt. Bitte prüfe den Eintrag.');
      }
      return (whole?'Die Serie „':'„') + saved.title + '“ ist verschoben.';
    }
    await deleteEvent(fresh,options);
    window.dispatchEvent(new Event('dashbo:calendar-created'));
    return (whole?'Die Serie „':'„') + fresh.title + '“ ist gelöscht.';
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (/\b(409|412)\b|event_changed|stale_event/i.test(message)) throw new Error(stale);
    if (/\b(401|403)\b|unauthorized|forbidden/i.test(message)) throw new Error('Dir fehlt die Berechtigung für diese Kalenderänderung.');
    throw error;
  }
}

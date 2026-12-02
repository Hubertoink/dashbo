import type { MusicQuery, MusicSuggestion, MusicPlayback } from './stores/muso';

export type OfferedMusic = { items: MusicSuggestion[]; query: MusicQuery };
export type ListedCrates = {names:string[]; start:number; next:number};
export type PlayedMusic = {query:MusicQuery; record:MusicPlayback; pair:OfferedMusic|null; statusAtPlay?:CurrentRecord|null};

function spokenPhrase(transcript: string): string {
  return transcript.toLocaleLowerCase('de').replace(/[\s\p{P}]+/gu, ' ').trim();
}

/** Resolve "aus der zweiten" on-device. Only the displayed page establishes an order. */
export function listedCrateQuery(input: MusicQuery, list: ListedCrates | null, transcript: string): MusicQuery {
  if (!list) return input;
  const phrase = spokenPhrase(transcript);
  const match = /^(?:(?:spiel(?:e)?|nimm|empfiehl)(?:\s+mir)?(?:\s+(?:etwas|was|musik|ein album))?\s+)?(?:aus\s+)?(?:die|der|das)\s+(erste|zweite|dritte|vierte|fünfte|letzte)[ns]?(?:\s+crate)?(?:\s+(?:bitte|ab))*$/u.exec(phrase);
  if (!match) return input;
  const ordinal = ['erste','zweite','dritte','vierte','fünfte'].indexOf(match[1]);
  const index = ordinal === -1 ? list.next - 1 : list.start + ordinal;
  if (index < list.start || index >= list.next) throw new Error('Diese Crate war nicht in der vorgelesenen Liste.');
  return {...input,category:'crates',crateName:list.names[index]};
}

// Keep the verified selection in its original collection even when a follow-up
// only says "das zweite". Muso rechecks membership against the current library.
export function selectionQuery(input: MusicQuery, previous: OfferedMusic | null, transcript: string): MusicQuery {
  if (!previous) return input;
  const normalize = (s?:string|null) => s?.trim().toLocaleLowerCase('de');
  const phrase = spokenPhrase(transcript);
  const ordinal = /^(?:(?:spiel(?:e)?|nimm)\s+)?(?:doch\s+)?(?:bitte\s+)?(?:das|den|die)\s+(erste[nms]?|zweite[nms]?|letzte[nms]?|dritte[nms]?)(?:\s+(?:album|platte|vorschlag))?(?:\s+(?:bitte|ab|davon))*$/u.exec(phrase);
  let choice: MusicSuggestion | undefined;
  if (previous.items.length === 1 && /^(?:ja(?:\s+(?:bitte|gern|gerne))?|gerne?|bitte)$/u.test(phrase)) {
    choice = previous.items[0];
  } else if (ordinal) {
    const word = ordinal[1].toLowerCase();
    const index = word.startsWith('erste') ? 0 : word.startsWith('zweite') ? 1 : word.startsWith('letzte') ? previous.items.length - 1 : 2;
    choice = previous.items[index];
    if (!choice) throw new Error('Diesen Vorschlag gab es nicht.');
  } else {
    const matches = previous.items.filter(item => normalize(item.album) === normalize(input.album) &&
      (!input.artist || normalize(item.artist) === normalize(input.artist)) &&
      (input.year == null || item.year === input.year));
    if (matches.length !== 1) return input;
    choice = matches[0];
    if (input.category && previous.query.category !== input.category ||
      input.crateName && normalize(input.crateName) !== normalize(previous.query.crateName)) return input;
  }
  return {...input, artist:choice.artist, album:choice.album, year:choice.year,
    ...(choice.albumId ? {albumId:choice.albumId} : {}),
    category:previous.query.category ?? null,
    crateName:previous.query.crateName ?? null,
    genre:input.genre ?? previous.query.genre, room:input.room ?? previous.query.room};
}

export function exactChoice(item: MusicSuggestion, offer: OfferedMusic): MusicQuery {
  const {other, excludeAlbumIds, ...scope} = offer.query;
  return {...scope, artist:item.artist, album:item.album, year:item.year,
    ...(item.albumId ? {albumId:item.albumId} : {})};
}

type MusicPlan = {choose: OfferedMusic} | {query: MusicQuery; scope: MusicQuery; pair: OfferedMusic|null};
type CurrentRecord = {hasRecord:boolean; album:string; albumArtist?:string; artist:string; albumId?:string};

/** Separate the concrete record we play from the criteria which should remain
 * when someone asks for a different record after this one. */
export function planMusic(input: MusicQuery, offered: OfferedMusic|null, played: PlayedMusic|null, transcript: string,
  mode:'play'|'suggest'='play', current?:CurrentRecord|null): MusicPlan {
  const phrase = spokenPhrase(transcript);
  const definiteOther = /^(?:(?:spiel(?:e)?|nimm)\s+)?(?:bitte\s+)?(?:das andere|die andere|den anderen)(?:\s+(?:album|platte|vorschlag))?(?:\s+(?:bitte|ab|davon))*$/u.test(phrase);
  const pair = offered ?? played?.pair ?? null;
  if (definiteOther && pair?.items.length === 2) {
    // The widget polls independently. Its unchanged snapshot can still describe
    // the previous record immediately after a newly acknowledged play.
    if (played && current === played.statusAtPlay) current = null;
    const same = (a:string,b:string) => a.trim().localeCompare(b.trim(),'de',{sensitivity:'accent'}) === 0;
    const currentId = current?.hasRecord ? current.albumId : played?.record.albumId;
    const matches = pair.items.filter(item => currentId ? item.albumId === currentId :
      current?.hasRecord && same(item.album,current.album) && same(item.artist,current.albumArtist || current.artist));
    const index = matches.length === 1 ? pair.items.indexOf(matches[0]) : -1;
    if (index < 0) return {choose:pair};
    return {query:exactChoice(pair.items[1-index],pair),scope:pair.query,pair};
  }
  if (!input.other) {
    const selected = selectionQuery(input,pair,transcript);
    if (selected !== input && pair) {
      const {other, excludeAlbumIds, ...exact} = selected;
      return {query:exact,scope:pair.query,pair};
    }
    return {query:input,scope:input,pair:null};
  }

  const old = offered?.query ?? played?.query;
  // The tool can echo the last acknowledgement. An artist, year or title
  // belonging to that record is not an implicit constraint on a replacement.
  const sources = [...(offered?.items ?? []), ...(played ? [played.record] : [])];
  const fromRecord = (key:'artist'|'year') => input[key] != null &&
    sources.some(item => item[key] === input[key]) && !phrase.includes(spokenPhrase(String(input[key])));
  const category = input.category ?? old?.category ?? null;
  const scope: MusicQuery = {
    genre:input.genre ?? old?.genre, artist:(fromRecord('artist') ? null : input.artist) ?? old?.artist,
    year:(fromRecord('year') ? null : input.year) ?? old?.year,
    room:input.room ?? old?.room, category,
    crateName:category === 'crates' ? input.crateName ?? old?.crateName : null
  };
  // Muso owns the current output and repeat cycle. Only rejected suggestions become hard exclusions.
  const rejectsOffer = /\b(?:keins|keines|keinen|nichts) (?:davon|von (?:denen|beiden))\b|\bander\S* als (?:die|diese|beide)\S* (?:vorschläge|alben|platten)\b/u.test(phrase);
  const excluded = mode === 'suggest' || rejectsOffer
    ? (offered?.items ?? []).map(item => item.albumId).filter((id):id is string=>Boolean(id)) : [];
  return {query:{...scope,other:true,...(excluded.length ? {excludeAlbumIds:excluded} : {})},scope,pair:null};
}

export function crateSummary(names: string[], start = 0): {message: string; next: number} {
  if (!names.length) return {message:'Du hast noch keine Crates in Muso.', next:0};
  if (start >= names.length) return {message:'Das waren alle Crates.', next:names.length};
  const shown: string[] = [];
  let message = '';
  for (const name of names.slice(start, start + 5)) {
    const clean = name.trim().replace(/\s+/gu,' ');
    const list = [...shown, clean];
    const remaining = names.length - start - list.length;
    const prefix = start ? 'Weitere Crates sind ' : names.length === 1 ? 'Deine Crate heißt ' : 'Deine Crates sind ';
    const line = prefix + new Intl.ListFormat('de-DE',{type:'conjunction'}).format(list) + '.' +
      (remaining ? ' ' + remaining + (remaining === 1 ? ' weitere Crate.' : ' weitere Crates.') : '');
    if (line.length > 200) break;
    shown.push(clean);
    message = line;
  }
  return {message:message || 'Dieser Crate-Name ist zu lang zum Vorlesen.', next:start + Math.max(1,shown.length)};
}

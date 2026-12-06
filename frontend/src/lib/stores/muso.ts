import { invoke } from '@tauri-apps/api/core';
import { writable } from 'svelte/store';

export type MusoLaunchTarget = 'widget' | 'app';
const launchTargetKey = 'dashbo_muso_launch_target';

export function readMusoLaunchTarget(): MusoLaunchTarget {
  try { return localStorage.getItem(launchTargetKey) === 'app' ? 'app' : 'widget'; }
  catch { return 'widget'; }
}

export function saveMusoLaunchTarget(target: MusoLaunchTarget) {
  localStorage.setItem(launchTargetKey, target);
}

type Playback = {
  hasRecord: boolean;
  canPlay: boolean;
  playback: 'playing' | 'paused' | 'stopped';
  title: string;
  artist: string;
  album: string;
  albumArtist?: string;
  year?: string | number;
  genre?: string;
  coverKey: string | null;
  output: number | null;
  outputName: string | null;
};

function command<T>(action: string, value: number | null = null) {
  return invoke<T>('muso_command', { action, value });
}

// Standby and responsive layouts can mount more than one view of the same player.
// Serialize their requests so a late poll cannot replace a confirmed control change.
let pending = Promise.resolve();
function enqueue<T>(operation: () => Promise<T>) {
  const result = pending.then(operation);
  pending = result.then(() => undefined, () => undefined);
  return result;
}

export const musoPlayback = writable<Playback | null>(null, () => {
  let active = true;
  let timer: ReturnType<typeof setTimeout>;
  async function poll() {
    if (document.visibilityState !== 'hidden') {
      await enqueue(async () => {
        if (!active) return;
        try { await reflect(await command<Playback>('status')); }
        catch (e) {
          musoPlayback.set(null);
          connectionMessage.set(String(e));
          currentArtKey = null;
          coverArt.set(null);
        }
      });
    }
    if (active) timer = setTimeout(poll, 2500);
  }
  void poll();
  return () => { active = false; clearTimeout(timer); };
});

export const connectionMessage = writable('Verbindung zu Muso wird hergestellt …');
export const coverArt = writable<string | null>(null);
let currentArtKey: string | null = null;

async function reflect(state: Playback) {
  musoPlayback.set(state);
  connectionMessage.set('');
  const key = state.coverKey;
  if (key === currentArtKey) return;
  currentArtKey = null;
  coverArt.set(null);
  if (!key) return;
  const art = await command<{key: string; url: string} | null>('cover', 0).catch(() => null);
  if (art?.key === key && art.url?.startsWith('data:image/jpeg;base64,')) {
    currentArtKey = key;
    coverArt.set(art.url);
  }
}

export const transport = (action: 'open' | 'previous' | 'next' | 'play' | 'pause') =>
  enqueue(async () => reflect(await command<Playback>(action)));
export const volume = () => enqueue(() => command<number>('volume'));
export const setVolume = (level: number) => enqueue(() => command<number>('setVolume', level));
export type Output = { id: number; name: string };
export const outputs = () => enqueue(() => command<Output[]>('outputs'));
export const selectOutput = (id: number | null) => enqueue(async () => {
  await command('selectOutput', id);
  await reflect(await command<Playback>('status'));
  return command<number>('volume');
});

export type HeosGroup = { gid: number; name: string; players: { pid: number; role: string }[] };
export type RoomSnapshot = {
  players: { pid: number; name: string; model: string }[];
  groups: HeosGroup[];
  output: number | null;
  presets: { preset_id: string; name: string; state: string; devices: { name: string }[] }[];
  presetError: string | null;
};
type RoomAction = { kind: 'refresh'; address?: string } | { kind: 'group'; members: number[]; previous: number[] }
  | { kind: 'preset'; id: string };

export function manageRooms(audio: RoomAction) {
  return enqueue(async () => {
    const snapshot = await invoke<RoomSnapshot>('muso_command', { action: 'audioRooms', audio });
    await reflect(await command<Playback>('status'));
    return snapshot;
  });
}

export function outputVolume(id: number | null, level?: number) {
  return enqueue(async () => {
    const state = await command<Playback>('status');
    await reflect(state);
    if (state.output !== id) throw new Error('Die Audioausgabe hat sich geändert.');
    return level === undefined ? command<number>('volume') : command<number>('setVolume', level);
  });
}

export type MusicQuery = {
  artist?: string | null;
  album?: string | null;
  genre?: string | null;
  room?: string | null;
  year?: number | null;
  category?: 'new' | 'crates' | null;
  crateName?: string | null;
  albumId?: string | null;
  other?: boolean | null;
  excludeAlbumIds?: string[] | null;
};
export type MusicSuggestion = {artist: string; album: string; genre: string | null; year: number | null; albumId?: string};
export type MusicPlayback = {artist: string; album: string; room: string; year: number | null; albumId?: string};

function isYear(value: unknown): value is number {
  return typeof value === 'number' && Number.isInteger(value) && value >= 1 && value <= 9999;
}

function validAlbumId(id: unknown): id is string {
  return typeof id === 'string' && id.length > 0 && id === id.trim()
    && !/\p{Cc}/u.test(id) && new TextEncoder().encode(id).length <= 160;
}

function musicQuery(input: MusicQuery) {
  function name(value: string | null | undefined) {
    if (value == null) return null;
    if (typeof value !== 'string' || !value.trim() || Array.from(value).length > 160 || /\p{Cc}/u.test(value)) {
      throw new Error('Ungültiger Name in der Musiksuche.');
    }
    return value.trim();
  }
  if (input.year != null && !isYear(input.year)) throw new Error('Ungültiges Albumjahr.');
  if (input.category != null && input.category !== 'new' && input.category !== 'crates') {
    throw new Error('Unbekannte Muso-Kategorie.');
  }
  const crateName = name(input.crateName);
  if (crateName && input.category !== 'crates') throw new Error('Ein Crate-Name gehört zur Kategorie Crates.');
  if (input.other != null && typeof input.other !== 'boolean') throw new Error('Ungültige Albumauswahl.');
  if (input.albumId != null && !validAlbumId(input.albumId)) throw new Error('Ungültige Muso-Album-ID.');
  const excluded = input.excludeAlbumIds;
  if (excluded != null && (!input.other || !Array.isArray(excluded) || excluded.length > 128 || !Array.from(excluded).every(validAlbumId))) {
    throw new Error('Ungültige ausgeschlossene Muso-Album-IDs.');
  }
  return {
    artist: name(input.artist), genre: name(input.genre), album: name(input.album), room: name(input.room), year: input.year ?? null,
    ...(input.category ? {category: input.category} : {}),
    ...(crateName ? {crateName} : {}),
    ...(input.albumId != null ? {albumId: input.albumId} : {}),
    ...(excluded != null ? {excludeAlbumIds: [...new Set(excluded)]} : {})
  };
}

function confirmsAlbum(id: unknown, query: ReturnType<typeof musicQuery>, other: boolean) {
  if (id === undefined) return !other && query.albumId === undefined;
  return validAlbumId(id) && (query.albumId === undefined || query.albumId === id)
    && !query.excludeAlbumIds?.includes(id);
}

function musicAction(mode: 'find' | 'play', other: boolean, query: ReturnType<typeof musicQuery>) {
  if (other) return mode === 'find' ? 'findOtherMusic' : 'playOtherMusic';
  if (mode === 'play' && query.albumId) return 'playMusicById';
  if (query.category) return mode === 'find' ? 'findCollectionMusic' : 'playCollectionMusic';
  return mode === 'find' ? 'findMusic' : 'playMusic';
}

export async function listMusicCrates(): Promise<string[]> {
  const names = await enqueue(() => invoke<string[]>('muso_command', {action: 'listCrates'}));
  if (!Array.isArray(names) || !names.every(name => typeof name === 'string' && name.trim())) {
    throw new Error('Ungültige Crate-Liste von Muso.');
  }
  return names;
}

export async function findMusic(input: Omit<MusicQuery, 'room'>): Promise<MusicSuggestion[]> {
  const query = musicQuery(input);
  const action = musicAction('find', input.other === true, query);
  const items = await enqueue(() => invoke<MusicSuggestion[]>('muso_command', {action, query}));
  if (!Array.isArray(items) || items.length > 3 || !items.every(item => typeof item?.artist === 'string'
    && item.artist.trim() && typeof item.album === 'string' && item.album.trim()
    && (item.genre === null || typeof item.genre === 'string') && (item.year == null || isYear(item.year))
    && (query.year === null || item.year === query.year)
    && confirmsAlbum(item.albumId, query, action === 'findOtherMusic'))) throw new Error('Ungültige Suchergebnisse von Muso.');
  return items.map(item => ({...item, year: item.year ?? null}));
}

export async function playMusic(input: MusicQuery): Promise<MusicPlayback> {
  const query = musicQuery(input);
  if (!input.other && !query.albumId && !query.artist && !query.genre && !query.album && query.year === null && !query.category) throw new Error('Interpret, Genre, Album, Jahr oder Kategorie angeben.');
  const action = musicAction('play', input.other === true, query);
  const result = await enqueue(() => invoke<MusicPlayback>('muso_command', {action, query}));
  if (![result?.artist, result?.album, result?.room].every(name => typeof name === 'string' && name.trim())
    || (result.year != null && !isYear(result.year)) || (query.year !== null && result.year !== query.year)
    || !confirmsAlbum(result.albumId, query, action === 'playOtherMusic')) {
    throw new Error('Muso hat die Wiedergabe nicht bestätigt.');
  }
  return {...result, year: result.year ?? null};
}

export async function playArtist(artist: string, room: string | null, album?: string | null) {
  if (!artist?.trim()) throw new Error('Ein Interpret wird benötigt.');
  return playMusic({artist, room, album});
}

import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { get } from 'svelte/store';
import { coverArt, findMusic, listMusicCrates, manageRooms, outputVolume, playArtist, playMusic, transport } from '../src/lib/stores/muso.ts';

globalThis.window = {crypto: globalThis.crypto};
afterEach(clearMocks);

test('a volume gesture for an old room cannot write to the newly selected room', async () => {
  const calls = [];
  mockIPC((_, {action, value}) => {
    calls.push(action);
    if (action === 'status') return {output:-12, coverKey:null};
    if (action === 'setVolume') return value;
    throw new Error(action);
  });
  await assert.rejects(outputVolume(null, 80), /Audioausgabe/);
  assert.deepEqual(calls, ['status']);
  assert.equal(await outputVolume(-12, 35), 35);
});

test('group edits send previous membership and refresh playback after confirmation', async () => {
  const edit = {kind:'group', members:[-12, 34], previous:[]};
  const actions = [];
  mockIPC((_, {action, audio}) => {
    actions.push(action);
    if (action === 'status') return {output:-12, coverKey:null};
    assert.deepEqual(audio, edit);
    return {output:-12, groups:[], players:[], presets:[], presetError:null};
  });
  assert.equal((await manageRooms(edit)).output, -12);
  assert.deepEqual(actions, ['audioRooms', 'status']);
});

test('returns only the suggestions Muso supplied and preserves the local genre label', async () => {
  const record = {artist: 'Photek', album: 'Modus', genre: 'Drum & Bass', year: null};
  mockIPC((cmd, {action, query}) => {
    assert.equal(cmd, 'muso_command');
    assert.equal(action, 'findMusic');
    assert.equal(query.room, null);
    return query.genre === 'DnB' ? [record] : [];
  });
  assert.deepEqual(await findMusic({genre: ' DnB '}), [record]);
  assert.deepEqual(await findMusic({genre: 'Absent'}), []);
  mockIPC(() => [{artist: 'Incomplete response'}]);
  await assert.rejects(findMusic({}), /Suchergebnisse/);
});

test('passes exact album and room to Muso, rejects incomplete confirmation and propagates room errors', async () => {
  const result = {artist: 'Photek', album: 'Modus', room: 'Küche', year: null};
  mockIPC((cmd, {action, query}) => {
    assert.equal(cmd, 'muso_command');
    assert.equal(action, 'playMusic');
    assert.equal(query.album, result.album);
    if (query.room !== result.room) throw new Error('Der angeforderte HEOS-Raum ist nicht erreichbar.');
    return result;
  });
  assert.deepEqual(await playMusic({...result, genre: 'DnB'}), result);
  assert.deepEqual(await playArtist(result.artist, result.room, result.album), result);
  await assert.rejects(playMusic({...result, room: 'Bad'}), /HEOS-Raum/);
  mockIPC(() => ({artist: result.artist, album: result.album}));
  await assert.rejects(playMusic({genre: 'DnB'}), /bestätigt/);
});

test('invalid voice criteria never reach Muso', async () => {
  let calls = 0;
  mockIPC(() => { calls++; });
  for (const input of [{}, {room: 'Küche'}, {genre: '\nDnB'}, {artist: 'a'.repeat(161)}, {year: '2010'}, {year: 0}, {year: 10000}, {year: 2010.5}]) {
    await assert.rejects(playMusic(input));
  }
  assert.equal(calls, 0);
});

test('a requested release year survives IPC and requires exactly that year in the acknowledgement', async () => {
  const match = {artist: 'Fixture', album: 'Ambient editions', genre: 'Ambient', year: 2010};
  const query = {genre: 'Ambient', year: 2010};
  let resultYear = 2010;
  mockIPC((cmd, request) => {
    assert.equal(request.query.year, 2010);
    return request.action === 'findMusic' ? [{...match,year:resultYear}] : {...match,room:'Kitchen',year:resultYear};
  });
  assert.deepEqual(await findMusic(query),[match]);
  assert.equal((await playMusic({year:2010})).year,2010);
  for (resultYear of [2025, null, undefined]) {
    await assert.rejects(findMusic(query), /Suchergebnisse/);
    await assert.rejects(playMusic(query), /bestätigt/);
  }
  mockIPC(() => [{artist:match.artist,album:match.album,genre:match.genre}]);
  assert.equal((await findMusic({genre:'Ambient'}))[0].year, null);
});

test('only the current cover is fetched, cached by key and cleared when the record changes', async () => {
  let key = 'first';
  let returnedKey = key;
  const calls = [];
  mockIPC((_, {action, value}) => {
    if (action !== 'cover') return {coverKey:key, sleeveKeys:['left','right']};
    calls.push(value);
    return {key:returnedKey, url:'data:image/jpeg;base64,' + returnedKey};
  });
  await transport('open');
  await transport('pause');
  assert.deepEqual(calls, [0]);
  assert.equal(get(coverArt), 'data:image/jpeg;base64,first');
  key = 'second';
  await transport('next');
  assert.equal(get(coverArt), null);
  returnedKey = key;
  await transport('play');
  assert.equal(get(coverArt), 'data:image/jpeg;base64,second');
  key = null;
  await transport('next');
  assert.equal(get(coverArt), null);
  assert.deepEqual(calls, [0,0,0]);
});

test('collection queries always use dedicated actions, including category-only playback', async () => {
  const record = {artist:'Fixture',album:'Collection record',genre:'Jazz',year:1994};
  const played = {...record, room:'Küche'};
  const requests = [];
  mockIPC((cmd, request) => {
    assert.equal(cmd,'muso_command');
    requests.push(request);
    if (request.action === 'listCrates') return ['Im Regal', 'Frühstück'];
    if (request.action === 'findCollectionMusic') return [record];
    if (request.action === 'playCollectionMusic') return played;
    throw new Error('Unbeschränkter Aufruf');
  });
  assert.deepEqual(await listMusicCrates(), ['Im Regal','Frühstück']);
  assert.deepEqual(requests.shift(), {action:'listCrates'});
  assert.deepEqual(await findMusic({category:'crates',crateName:'  Im Regal  ',year:1994}), [record]);
  assert.deepEqual(requests.shift(), {action:'findCollectionMusic',query:{
    artist:null,genre:null,album:null,room:null,year:1994,category:'crates',crateName:'Im Regal'
  }});
  for (const category of ['new','crates']) {
    assert.deepEqual(await playMusic({category}), played);
    assert.deepEqual(requests.shift(), {action:'playCollectionMusic',query:{
      artist:null,genre:null,album:null,room:null,year:null,category
    }});
  }
});

test('bad scopes do not call IPC; an old player cannot fall back to general playback', async () => {
  const actions=[];
  mockIPC((_, {action}) => { actions.push(action); throw new Error('Invalid Muso control request'); });
  for (const input of [{category:'other'},{crateName:'Jazz'},{category:'new',crateName:'Jazz'},
    {category:'crates',crateName:'   '},{category:'crates',crateName:'Jazz\n'},{category:'crates',crateName:'a'.repeat(161)}]) {
    await assert.rejects(playMusic(input)); await assert.rejects(findMusic(input));
  }
  assert.deepEqual(actions,[]);
  await assert.rejects(findMusic({category:'new'}), /Invalid Muso/);
  await assert.rejects(playMusic({category:'crates',crateName:'Jazz',room:'Küche'}), /Invalid Muso/);
  assert.deepEqual(actions,['findCollectionMusic','playCollectionMusic']);
});

test('normal requests retain their wire shape and crate listing validates results', async () => {
  mockIPC((_, {action,query}) => {
    assert.equal(action,'findMusic');
    assert.deepEqual(query,{artist:null,genre:null,album:null,room:null,year:2001});
    return [];
  });
  assert.deepEqual(await findMusic({year:2001,category:null,crateName:null}),[]);
  mockIPC(()=>[]);
  assert.deepEqual(await listMusicCrates(),[]);
  mockIPC(()=>['Jazz', {}]);
  await assert.rejects(listMusicCrates(),/Crate-Liste/);
});

test('alternative search and playback carry the same filters and return confirmed local album IDs', async () => {
  const record = {artist:'Fixture',album:'Same title',genre:'Jazz',year:1994,albumId:'local:2'};
  const played = {...record,room:'Kitchen'};
  const filter = {artist:'Fixture',album:'Same title',genre:'Jazz',year:1994,category:'crates',crateName:'Night'};
  const requests = [];
  mockIPC((_, request) => {
    requests.push(request);
    return request.action.startsWith('find') ? [record] : played;
  });
  const alternatives = {...filter,other:true,excludeAlbumIds:['local:1','local:1']};
  assert.deepEqual(await findMusic(alternatives), [record]);
  assert.deepEqual(await playMusic({...alternatives,room:'Kitchen'}), played);
  assert.deepEqual(requests.splice(0), [
    {action:'findOtherMusic',query:{...filter,room:null,excludeAlbumIds:['local:1']}},
    {action:'playOtherMusic',query:{...filter,room:'Kitchen',excludeAlbumIds:['local:1']}}
  ]);
  assert.equal((await playMusic({other:true})).albumId, 'local:2');
  assert.equal(requests.pop().action, 'playOtherMusic');
  assert.equal((await findMusic({genre:'Jazz'}))[0].albumId, 'local:2');
  assert.equal(requests.pop().action, 'findMusic');
  assert.equal((await playMusic({albumId:'local:2',category:'new'})).albumId, 'local:2');
  assert.deepEqual(requests.pop(), {action:'playMusicById',query:{
    albumId:'local:2',category:'new',room:null,artist:null,album:null,genre:null,year:null
  }});
  mockIPC(() => []);
  assert.deepEqual(await findMusic({other:true}), []);
});

test('legacy rejection, a repeated record or an unconfirmed album never cause a playback retry', async () => {
  const played = {artist:'Fixture',album:'Same title',genre:'Jazz',year:null,room:'Kitchen'};
  const actions = [];
  let reply;
  mockIPC((_, {action}) => {
    actions.push(action);
    if (reply === 'legacy') throw new Error('Diese Muso-Version bitte aktualisieren.');
    return action.startsWith('find') ? [reply] : reply;
  });
  for (reply of ['legacy', played, {...played,albumId:'a'}, {...played,albumId:' '}, {...played,albumId:null}]) {
    const filter = {other:true,genre:'Jazz',excludeAlbumIds:['a']};
    await assert.rejects(playMusic(filter));
    await assert.rejects(findMusic(filter));
    assert.deepEqual(actions.splice(0), ['playOtherMusic','findOtherMusic']);
    await assert.rejects(playMusic({album:'Same title',albumId:'b'}));
    assert.deepEqual(actions.splice(0), ['playMusicById']);
  }
});

test('malformed album identifiers never reach the player', async () => {
  let calls = 0;
  mockIPC(() => { calls++; });
  for (const input of [
    {other:'true'}, {other:false,excludeAlbumIds:[]}, {albumId:3}, {albumId:' leading'},
    {other:true,excludeAlbumIds:'a'}, {other:true,excludeAlbumIds:['bad\n']},
    {other:true,excludeAlbumIds:['ü'.repeat(81)]}, {other:true,excludeAlbumIds:[undefined]},
    {other:true,excludeAlbumIds:Array(129).fill('a')}
  ]) {
    await assert.rejects(playMusic({...input,genre:'Jazz'}));
    await assert.rejects(findMusic(input));
  }
  assert.equal(calls,0);
});

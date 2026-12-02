import assert from 'node:assert/strict';
import {test} from 'node:test';
import {crateSummary, listedCrateQuery, selectionQuery, planMusic, exactChoice} from '../src/lib/voiceMusic.ts';

const items = [
  {artist:'Fixture A',album:'Nebel',genre:'Ambient',year:1993},
  {artist:'Fixture B',album:'Hafen',genre:'Ambient',year:1987}
];
test('a follow-up keeps the scope and verified album from the actual offer', () => {
  for (const scope of [{category:'new',crateName:null},{category:'crates',crateName:'Nachtfahrt'},{category:'crates',crateName:null}]) {
    const offer = {items,query:{...scope,genre:'Ambient',room:'Küche'}};
    const expected = {...scope, artist:'Fixture B',album:'Hafen', year:1987,genre:'Ambient',room:'Küche'};
    assert.deepEqual(selectionQuery({artist:null,album:null},offer,'Das zweite bitte.'),expected);
    assert.deepEqual(selectionQuery({album:'Hafen'},offer,'Spiel Hafen.'),expected);
    assert.throws(()=>selectionQuery({},offer,'Das dritte.'),/Vorschlag/);
  }
});

test('unrelated music and a new explicit crate do not inherit an older crate', () => {
  const offer={items,query:{category:'crates',crateName:'Bisherige'}};
  const next={album:'Hafen',category:'crates',crateName:'Andere'};
  assert.deepEqual(selectionQuery(next,offer,'Hafen aus der Crate Andere'),next);
  assert.deepEqual(selectionQuery({genre:'Soul'},offer,'Spiele Soul'),{genre:'Soul'});
});

test('lists contain whole names, fit the toast, and continue without skipping a crate', () => {
  assert.equal(crateSummary([]).message,'Du hast noch keine Crates in Muso.');
  assert.equal(crateSummary(['Nachtfahrt']).message,'Deine Crate heißt Nachtfahrt.');
  const names=Array.from({length:11},(_,i)=>'Crate '+i+' '+String.fromCharCode(65+i).repeat(100));
  let start=0;
  while(start<names.length) {
    const {message,next}=crateSummary(names,start);
    assert.ok(message.length<=200);
    assert.ok(next>start);
    for (const name of names.slice(start,next)) assert.ok(message.includes(name));
    start=next;
  }
  assert.equal(crateSummary(names,start).message,'Das waren alle Crates.');
});

test('a spoken list position selects the real crate on that page only', () => {
  const page={names:['Vorher','Abend','Hafen'],start:1,next:3};
  assert.deepEqual(listedCrateQuery({genre:'Soul'},page,'Spiel mir etwas aus der zweiten Crate.'),
    {genre:'Soul',category:'crates',crateName:'Hafen'});
  assert.throws(()=>listedCrateQuery({},page,'aus der dritten bitte'),/Liste/);
  assert.deepEqual(listedCrateQuery({category:'new'},page,'Spiele Musik aus NEU.'),{category:'new'});
});

test('another album keeps the requested filters but leaves output and playback rotation to Muso', () => {
  const pair={items:items.map((item,i)=>({...item,albumId:'id'+i})),query:{genre:'Ambient',category:'crates',crateName:'Nachts'}};
  for (const record of pair.items) {
    const played={query:pair.query,record:{...record,room:'Dieser Computer'},pair};
    const {query}=planMusic({other:true,album:record.album,artist:record.artist,year:record.year},null,played,'Ein anderes bitte');
    assert.equal(query.genre,'Ambient');
    assert.equal(query.crateName,'Nachts');
    assert.equal(query.album,undefined);
    assert.equal(query.artist,undefined);
    assert.equal(query.year,undefined);
    assert.equal(query.room,undefined);
    assert.equal(query.excludeAlbumIds,undefined);
  }
  assert.equal(planMusic({other:true,genre:'Ambient'},pair,null,'Spiele ein anderes Ambient-Album').query.excludeAlbumIds,undefined);
  const rejected=planMusic({other:true},pair,null,'keins davon').query;
  assert.deepEqual(rejected.excludeAlbumIds,['id0','id1']);
  assert.deepEqual(planMusic({other:true},pair,null,'Weitere Vorschläge','suggest').query.excludeAlbumIds,['id0','id1']);
  assert.equal(planMusic({other:true,room:'Bad'},pair,null,'ein anderes im Bad').query.room,'Bad');
});

test('another of two offered records requires a known opposite; buttons and ordinal select exact IDs', () => {
  const pair={items:items.map((item,i)=>({...item,albumId:'id'+i})),query:{genre:'Ambient',room:'Küche'}};
  const ambiguous=planMusic({other:true},pair,null,'das andere bitte');
  assert.equal(ambiguous.choose,pair);
  const manual={hasRecord:true,album:'Nebel',artist:'Fixture A'};
  assert.equal(planMusic({other:true},pair,null,'das andere bitte','play',manual).query.albumId,'id1');
  const played={query:pair.query,record:{...pair.items[0],room:'Küche'},pair};
  assert.equal(planMusic({other:true},null,played,'das andere bitte').query.albumId,'id1');
  assert.equal(planMusic({},pair,null,'das zweite').query.albumId,'id1');
  assert.equal(planMusic({},pair,null,'Das erste, bitte.').query.albumId,'id0');
  assert.equal(planMusic({},{...pair,items:[pair.items[1]]},null,'Ja, gerne!').query.albumId,'id1');
  assert.equal(exactChoice(pair.items[1],pair).albumId,'id1');
});

test('a repeated broad genre request after choosing an album sends only the new criteria to Muso', () => {
  const pair={items:items.map((item,i)=>({...item,albumId:'id'+i})),query:{genre:'Ambient',room:'Küche',category:'crates',crateName:'Favoriten'}};
  const old={query:pair.query,record:{...pair.items[1],room:'Küche'},pair};
  const input={genre:'Ambient',other:false,artist:null,album:null,year:null,room:null,category:null,crateName:null};
  for (const transcript of ['Spiele ein Ambient-Album ab!', 'Spiel ein Ambientalbum ab.']) {
    assert.deepEqual(planMusic(input,null,old,transcript),{query:input,scope:input,pair:null});
  }
  assert.equal(planMusic({},null,old,'Das zweite, bitte.').query.albumId,'id1');
});

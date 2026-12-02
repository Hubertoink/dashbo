import assert from 'node:assert/strict';
import {after, afterEach, test} from 'node:test';
import {fileURLToPath} from 'node:url';
import {createServer} from 'vite';
import {mockIPC, clearMocks} from '@tauri-apps/api/mocks';

const server = await createServer({configFile:false,root:fileURLToPath(new URL('../',import.meta.url)),
  appType:'custom',server:{middlewareMode:true,hmr:false,watch:null}});
const {prepareCalendarChange:prepare,chooseCalendarChange:choose,applyCalendarChange:apply} =
  await server.ssrLoadModule('/src/lib/voiceCalendarChange.ts');
const previous = process.env.TZ;
process.env.TZ='Europe/Berlin';
const originalFetch=globalThis.fetch;
after(()=>{ if(previous===undefined)delete process.env.TZ;else process.env.TZ=previous; return server.close(); });
let token='profile';
globalThis.window={crypto:globalThis.crypto,dispatchEvent() {}};
globalThis.localStorage={getItem:()=>token};
afterEach(()=>{clearMocks(); token='profile'; globalThis.fetch=originalFetch; globalThis.isTauri=true;});
const row=(extra={})=>({id:3,occurrenceId:'3:october',source:'dashbo',title:'Training',allDay:false,
  startAt:'2026-10-30T17:00:00.000Z',endAt:'2026-10-30T18:00:00.000Z',updatedAt:'2026-10-02T11:00:00.000Z',
  location:'Halle',description:null,persons:[],tag:null,person:null,recurrence:null,...extra});
const series=(extra={})=>row({recurrence:{freq:'weekly',interval:1,until:'2026-12-30T22:59:59.999Z',timeZone:'Europe/Berlin'},
  seriesStartAt:'2026-10-02T16:00:00.000Z',seriesEndAt:'2026-10-02T17:00:00.000Z',...extra});
const args=(extra={})=>({operation:'delete',title:'Training',date:'2026-10-30',time:null,newDate:null,newTime:null,scope:null,...extra});

function fixture(initial,{web=false,write}={}) {
  const state={rows:initial,reads:[],writes:[]};
  function handle(method,url,body) {
    const path=new URL(url,'http://fixture.invalid');
    if(path.pathname==='/outlook/dashbohub')return {linked:true,calendarId:12};
    if(method==='GET') {
      state.reads.push(path);
      assert.equal(path.searchParams.get('fresh'),'1');
      return structuredClone(state.rows);
    }
    state.writes.push({method,path,body});
    return write ? write(body) : undefined;
  }
  globalThis.isTauri=!web;
  if(web) globalThis.fetch=async (url,init)=>{
    const result=handle(init?.method??'GET',url,init?.body && JSON.parse(init.body));
    return result===undefined ? new Response(null,{status:204}) : Response.json(result);
  };
  else mockIPC((cmd,{method,path,body})=>{assert.equal(cmd,'desktop_request');return handle(method,path,body);});
  return state;
}

test('real title/day/time filters; source-colliding IDs need a choice, then exactly one confirmed hosted delete',async()=>{
  const web=row({source:'web',webCalendarId:12});
  const fixtureState=fixture([row(),web,row({id:7,startAt:'2026-10-30T14:00:00Z'}),row({id:9,title:'Besprechung'}),
    row({id:10,startAt:'2026-10-29T11:00:00Z',endAt:null})]);
  const choices=await prepare(args({title:'Training',time:'18:00'}));
  assert.equal(choices.kind,'choose');assert.equal(choices.choices.length,2);
  await assert.rejects(choose(choices,'made-up'));
  const hosted=choices.choices.find(c=>c.label.includes('Familien-Webkalender'));
  const pending=await choose(choices,hosted.id);
  assert.equal(pending.kind,'confirm');assert.match(pending.message,/Training.*30\. Oktober.*18:00/);
  assert.deepEqual(fixtureState.writes,[]);
  assert.match(await apply(pending),/gelöscht/);
  await assert.rejects(apply(pending),/Bestätigung/);
  const [{method,path}]=fixtureState.writes;
  assert.equal(method,'DELETE');assert.equal(path.pathname,'/outlook/dashbohub/events/3');
  assert.equal(path.searchParams.get('calendarId'),'12');assert.equal(path.searchParams.get('expectedUpdatedAt'),web.updatedAt);
  assert.equal(fixtureState.writes.length,1);assert.equal(fixtureState.reads.length,2);
});

test('refuses Outlook, indistinguishable records, missing titles, profile changes, stale or disappeared records',async()=>{
  fixture([row({source:'outlook',id:0})]);
  assert.match((await prepare(args())).message,/schreibgeschützt/);
  const state=fixture([row(),row({id:6,occurrenceId:'6:same'})]);
  const ambiguous=await prepare(args());
  assert.equal((await choose(ambiguous,ambiguous.choices[0].id)).kind,'done');
  await assert.rejects(prepare(args({title:'  '})));
  state.rows=[row()];
  assert.equal((await prepare(args({title:'Unbekannt'}))).kind,'done');
  assert.equal((await prepare(args({scope:'series'}))).kind,'done');
  for(const changed of [[],[row({updatedAt:'2026-10-03T11:00:00Z'})],[row({location:'Anderer Raum'})]]) {
    const ask=await prepare(args());state.rows=changed;await assert.rejects(apply(ask),/geändert/);state.rows=[row()];
  }
  const pending=await prepare(args());token='different';await assert.rejects(apply(pending),/geändert/);
  assert.deepEqual(state.writes,[]);
});

test('series scope needs a separate choice and moves the master across DST while retaining the inclusive end',async()=>{
  const e=series();
  const state=fixture([e],{write:body=>({...e,...body})});
  const scope=await prepare(args({operation:'move',newDate:'2026-10-31',newTime:'19:30'}));
  assert.deepEqual(scope.choices.map(c=>c.id),['occurrence','series']);
  const pending=await choose(scope,'series');assert.match(pending.message,/ganze Serie.*3\. Oktober 2026 um 19:30 Uhr.*Serienende/);
  assert.deepEqual(state.writes,[]);await apply(pending);
  const [{body,path}]=state.writes;assert.equal(path.pathname,'/events/3');
  assert.deepEqual(body,{scope:'series',expectedUpdatedAt:e.updatedAt,startAt:'2026-10-03T17:30:00.000Z',endAt:'2026-10-03T18:30:00.000Z'});
});

test('an explicit occurrence uses its original start; the replacement response can have its own id',async()=>{
  const e=series();
  const state=fixture([e],{web:true,write:body=>({...e,...body,id:8,recurrence:null})});
  const pending=await prepare(args({scope:'occurrence',operation:'move',newTime:'20:15'}));
  assert.match(pending.message,/20:15/);await apply(pending);
  const [{path,body}]=state.writes;assert.equal(path.pathname,'/api/events/confirmed/3');
  assert.equal(body.scope,'occurrence');assert.equal(body.occurrenceStartAt,e.startAt);
  assert.equal(body.startAt,'2026-10-30T19:15:00.000Z');assert.equal(body.endAt,'2026-10-30T20:15:00.000Z');
  const del=await prepare(args({scope:'occurrence'}));await apply(del);
  assert.equal(state.writes[1].path.searchParams.get('scope'),'occurrence');
  assert.equal(state.writes[1].path.searchParams.get('occurrenceStartAt'),e.startAt);
});

test('a multiday all-day event keeps its local end through spring DST, while missing masters and nonexistent hours cannot shift',async()=>{
  const e=row({startAt:'2026-03-21T23:00:00.000Z',endAt:'2026-03-23T22:59:59.999Z',allDay:true});
  const state=fixture([e],{write:body=>({...e,...body})});
  const pending=await prepare(args({date:'2026-03-23',operation:'move',newDate:'2026-03-29'}));
  await apply(pending);assert.equal(state.writes[0].body.startAt,'2026-03-28T23:00:00.000Z');assert.equal(state.writes[0].body.endAt,'2026-03-30T21:59:59.999Z');
  state.rows=[series({seriesStartAt:undefined})];
  await assert.rejects(prepare(args({scope:'series',operation:'move',newTime:'19:00'})),/Serienbeginn/);
  state.rows=[row()];
  await assert.rejects(prepare(args({operation:'move',newDate:'2027-03-28',newTime:'02:10'})),/nicht eindeutig/);
  assert.equal(state.writes.length,1);
});

test('a competing edit, write denial or wrong acknowledgement causes no retry',async()=>{
  for(const error of ['HTTP 409','HTTP 403','bad ack']) {
    const state=fixture([row()],{write:()=>{if(error==='bad ack')return row();throw new Error(error);}});
    const pending=await prepare(args({operation:'move',newTime:'19:00'}));
    await assert.rejects(apply(pending),/geändert|Berechtigung|bestätigt/);
    await assert.rejects(apply(pending),/Bestätigung/);assert.equal(state.writes.length,1);
  }
});

test('a title-only search groups one series, requests a date only for a single occurrence, and describes the entire series before deletion',async()=>{
  const day=new Date();
  day.setDate(day.getDate()+1);day.setHours(15,0,0,0);
  const later=new Date(day);later.setDate(day.getDate()+7);
  const a=series({startAt:day.toISOString(),endAt:null,occurrenceId:'first',seriesStartAt:day.toISOString(),seriesEndAt:null});
  const b={...a,startAt:later.toISOString(),occurrenceId:'second'};
  const q=args({date:null});
  const fixtureState=fixture([b,a]);
  const grouped=await prepare(q);
  assert.deepEqual(grouped.choices.map(c=>c.id),['occurrence','series']);
  const dates=await choose(grouped,'occurrence');assert.equal(dates.kind,'choose');assert.equal(dates.choices.length,2);
  const one=await choose(dates,dates.choices[1].id);assert.equal(one.kind,'confirm');assert(!one.message.includes('ganze Serie'));
  const all=await choose(await prepare(q),'series');assert.match(all.message,/ganze Serie.*wöchentlich, ab .*bis einschließlich/);
  fixtureState.rows.push({...b,id:27,title:'Training',occurrenceId:'single',recurrence:null,location:'Draußen'});
  const mixed=await prepare(q);assert.equal(mixed.choices.length,2);assert(mixed.choices.some(c=>c.label.includes('Draußen')));
  const explicit=await prepare({...q,scope:'series'});assert.equal(explicit.kind,'confirm');
  assert.deepEqual(fixtureState.writes,[]);
});

test('month-end clamping reconstructs a master that yields the requested occurrence',async()=>{
  const e=series({startAt:'2026-02-28T17:00:00.000Z',endAt:'2026-02-28T18:00:00.000Z',
    seriesStartAt:'2026-01-31T17:00:00.000Z',seriesEndAt:'2026-01-31T18:00:00.000Z',
    recurrence:{freq:'monthly',interval:1,until:null,timeZone:'Europe/Berlin'}});
  const state=fixture([e],{write:body=>({...e,...body})});
  const p=await prepare(args({date:'2026-02-28',newDate:'2026-02-27',operation:'move',scope:'series'}));
  assert.match(p.message,/27\. Januar 2026/);await apply(p);assert.equal(state.writes[0].body.startAt,'2026-01-27T17:00:00.000Z');
  const timeOnly=await prepare(args({date:'2026-02-28',newTime:'19:30',operation:'move',scope:'series'}));
  await apply(timeOnly);assert.equal(state.writes[1].body.startAt,'2026-01-31T18:30:00.000Z');
  const march={...e,startAt:'2026-03-30T16:00:00.000Z',endAt:null,seriesStartAt:'2026-02-28T17:00:00.000Z'};
  state.rows=[march];
  await assert.rejects(prepare(args({date:'2026-03-30',newDate:'2026-03-31',operation:'move',scope:'series'})),/Monatsmuster/);
  assert.equal(state.writes.length,2);
});

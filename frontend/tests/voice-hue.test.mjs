import assert from 'node:assert/strict';
import {test} from 'node:test';
import {beginHue,replyHue} from '../src/lib/voiceHue.ts';

const empty={targetKind:null,targetName:null,roomName:null,on:null,brightness:null,delta:null,hex:null,colorName:null,kelvin:null};
const lamp={id:'a',kind:'light',name:'Sofa',room:'Wohnzimmer',dimming:true,color:true,mirekMin:160,mirekMax:450};
const room={...lamp,id:'r',kind:'room',name:'Wohnzimmer',room:null};
const zone={...room,id:'z',kind:'zone',name:'Oben'};
const home={...room,id:'h',kind:'all',name:'Alle Lichter'};
test('touch and numeric choices also reach targets beyond the three read aloud', async () => {
  const targets = Array.from({length:6}, (_, i) => ({...lamp, id:String(i), name:'Lampe '+i}));
  const f = fixture(targets);
  const {prompt} = await beginHue({...empty,on:true}, 'Licht an', f.request, () => true);
  await replyHue(prompt, 'Nummer 5', f.request, () => true);
  assert.equal(f.writes[0].path, '/hue/targets/4/state');
});
function fixture(targets=[lamp,room,zone,home],ack={ok:true}) {
  const writes=[];
  return {writes,request:async (path,init) => {
    if (!init) {assert.equal(path,'/hue/targets'); return {targets};}
    assert.equal(init.method,'POST');
    writes.push({path,body:JSON.parse(init.body)});
    return ack;
  }};
}
const live=()=>true;
test('model commands resolve active Hue targets by local name and send bounded real values',async()=>{
  const f=fixture();
  for (const [command,words,path,body] of [
    [{targetKind:'room',targetName:'Wohnzimmer',on:false},'Mach das Licht im Wohnzimmer aus','r',{on:false}],
    [{targetKind:'zone',targetName:'Oben',delta:-15},'Dimme die Zone Oben um 15 Prozent','z',{delta:-15}],
    [{targetName:'Sofa',roomName:'Wohnzimmer',brightness:134},'Stell Sofa im Wohnzimmer auf 134 Prozent','a',{brightness:100,on:true}],
    [{targetName:'Sofa',brightness:0},'Stell Sofa auf 0 Prozent','a',{on:false}],
    [{targetName:'Sofa',hex:'#00FF00',colorName:'Grün'},'Mach Sofa grün','a',{hex:'#00FF00',on:true}],
    [{targetName:'Sofa',kelvin:12000},'Stell Sofa auf 12000 Kelvin','a',{mirek:160,on:true}],
    [{targetKind:'all',on:false},'Schalte alle Lichter aus','h',{on:false}]
  ]) {
    const result=await beginHue({...empty,...command},words,f.request,live);
    assert.equal(result.changed,true);
    assert.equal(f.writes.at(-1).path,'/hue/targets/'+path+'/state');
    for (const [k,v] of Object.entries(body)) assert.equal(f.writes.at(-1).body[k],v);
  }
});
test('an ambiguous or missing target only asks. Local answers resolve a specific stored ID',async()=>{
  const f=fixture([lamp,{...lamp,id:'b',room:'Küche'}]);
  const step=await beginHue({...empty,targetName:'Sofa',delta:10},'Mach Sofa heller',f.request,live);
  assert.equal(f.writes.length,0);
  assert.match(step.message,/Küche/);
  assert.match(step.message,/Wohnzimmer/);
  assert.ok((await replyHue(step.prompt,'das dritte',f.request,live)).prompt);
  assert.equal((await replyHue(step.prompt,'schnorfel blargh',f.request,live)).prompt,null);
  assert.equal(f.writes.length,0);
  const next=await replyHue(step.prompt,'in der Küche',f.request,live);
  assert.ok(next.changed);
  assert.equal(f.writes[0].path,'/hue/targets/b/state');
  await replyHue(step.prompt,'das zweite bitte',f.request,live);
  assert.equal(f.writes[1].path,'/hue/targets/a/state');
  await replyHue(step.prompt,'nein danke',f.request,live);
  assert.equal(f.writes.length,2);
  const one=fixture([lamp]);
  for(const [name,spoken] of [[null,'Mach das Licht an'],['Sofa','Mach das Licht an'],['Neu','Mach Neu an']]){
    assert.ok((await beginHue({...empty,on:true,targetName:name},spoken,one.request,live)).prompt);
    assert.equal(one.writes.length,0);
  }
});
test('physical commands require live scope, supported capabilities and a positive bridge acknowledgement',async()=>{
  const f=fixture();
  await assert.rejects(beginHue({...empty,targetKind:'all',on:false},'Schalte alle Lichter in der Küche aus',f.request,live));
  await assert.rejects(beginHue({...empty,targetKind:'all',on:false},'Mach das Licht aus',f.request,live));
  await assert.rejects(beginHue({...empty,targetName:'Sofa',on:true},'Sofa an',f.request,()=>false));
  assert.equal(f.writes.length,0);
  const white=fixture([{...lamp,color:false,dimming:false,mirekMin:null,mirekMax:null}]);
  for (const args of [{hex:'#ff0000'},{brightness:42},{kelvin:4000}])
    await assert.rejects(beginHue({...empty,targetName:'Sofa',...args},'Sofa einstellen',white.request,live));
  assert.equal(white.writes.length,0);
  const rgb=fixture([{...lamp,mirekMin:null,mirekMax:null}]);
  const approx=await beginHue({...empty,targetName:'Sofa',kelvin:2700,colorName:'Warmweiß'},'Sofa warmweiß',rgb.request,live);
  assert.match(approx.message,/angenähert/);
  const missing=fixture([lamp],{ok:false});
  await assert.rejects(beginHue({...empty,targetName:'Sofa',on:true},'Sofa an',missing.request,live),/nicht bestätigt/);
});

test('only an explicit local reference can reuse the same recently confirmed target',async()=>{
  const f=fixture();
  const initial=await beginHue({...empty,targetKind:'room',targetName:'Wohnzimmer',on:true},'Wohnzimmer einschalten',f.request,live);
  const command={...empty,delta:-10};
  const recent={target:initial.target,at:Date.now()};
  await beginHue(command,'mach es dort dunkler',f.request,live,recent);
  assert.equal(f.writes[1].path,'/hue/targets/r/state');
  for (const [words,memory] of [['hier dunkler',recent],['dort dunkler',{...recent,at:Date.now()-121000}],['dort dunkler',{...recent,target:home}],['dort dunkler',{...recent,target:{...room,name:'Altes Zimmer'}}],['dort Sofa dunkler',recent]]) {
    const result=await beginHue(command,words,f.request,live,memory);
    assert.ok(result.prompt);
  }
  assert.equal(f.writes.length,2);
});

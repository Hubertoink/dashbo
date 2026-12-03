export type HueKind = 'light' | 'room' | 'zone' | 'all';
export type HueTarget = {
  id:string; kind:HueKind; name:string; room:string|null;
  dimming:boolean; color:boolean; mirekMin:number|null; mirekMax:number|null;
};
export type HueCommand = {
  targetKind:HueKind|null; targetName:string|null; roomName:string|null;
  on:boolean|null; brightness:number|null; delta:number|null; hex:string|null; colorName:string|null; kelvin:number|null;
};
export type HuePrompt = {args:HueCommand; choices:HueTarget[]};
export type HueMemory = {target:HueTarget;at:number};
export const hueMemoryFresh = (memory:HueMemory|null,now=Date.now()) =>
  !!memory && now >= memory.at && now-memory.at <= 120_000;
type HueRequest = <T>(path:string, init?:RequestInit) => Promise<T>;
export type HueStep = {message:string; prompt:HuePrompt|null; changed:boolean; target?:HueTarget};

function normalized(value:string) {
  return value.toLocaleLowerCase('de').replace(/ä/g,'ae').replace(/ö/g,'oe').replace(/ü/g,'ue')
    .replace(/ß/g,'ss').normalize('NFKD').replace(/\p{M}/gu,'').replace(/[^\p{L}\p{N}]+/gu,' ').trim();
}
export function hueLabel(t:HueTarget) {
  if (t.kind === 'all') return t.name;
  const kind = {light:'Lampe',room:'Raum',zone:'Zone'}[t.kind];
  return kind + ' ' + t.name + (t.room ? ' im Raum ' + t.room : '');
}
function explicitAll(words:string) {
  return /\b(?:alle (?:lichter|lampen)|(?:das )?licht (?:ueberall|im (?:ganzen|gesamten) haus)|ueberall (?:das )?licht)\b/u.test(words)
    && !/\b(?:ausser|bis auf|ohne|nur|in der|in den|in meinem|im (?!ganzen haus|gesamten haus))\b/u.test(words);
}
function ask(args:HueCommand, choices:HueTarget[], unknown=false):HueStep {
  if (!choices.length) throw new Error('Dafür finde ich kein passendes Hue-Ziel.');
  const names = choices.slice(0,3).map((t,i) => (i+1) + '. ' + hueLabel(t)).join(', ');
  const opening = unknown ? 'Dieses Hue-Ziel finde ich nicht.' : 'Welches Hue-Ziel meinst du?';
  return {prompt:{args,choices},changed:false,message:opening + ' ' + names + '. Sag den Namen oder die Nummer.'};
}
function numeric(v:number|null) {
  if (v !== null && !Number.isSafeInteger(v)) throw new Error('Der Lichtwert ist ungültig.');
  return v;
}
const clamp = (v:number,lo:number,hi:number) => Math.max(lo,Math.min(v,hi));
function state(args:HueCommand,target:HueTarget) {
  let {on} = args;
  const brightness = numeric(args.brightness), delta = numeric(args.delta), kelvin = numeric(args.kelvin);
  if (on !== null && typeof on !== 'boolean') throw new Error('Unklarer Lichtschalter.');
  if ((brightness !== null && delta !== null) || (args.hex !== null && kelvin !== null))
    throw new Error('Die Lichteinstellungen widersprechen sich.');
  const body:Record<string,unknown> = {name:target.name,room:target.room,kind:target.kind};
  const descriptions:string[] = [];
  if (brightness !== null) {
    const level = clamp(brightness,0,100);
    if (!level) on=false;
    else {
      if (!target.dimming) throw new Error('Dieses Hue-Ziel lässt sich nicht dimmen.');
      body.brightness=level;
      on ??= true;
      descriptions.push(level+' Prozent');
    }
  }
  if (delta !== null) {
    if (!target.dimming) throw new Error('Dieses Hue-Ziel lässt sich nicht dimmen.');
    if (!delta) throw new Error('Um wie viele Prozentpunkte soll sich die Helligkeit ändern?');
    body.delta=clamp(delta,-100,100);
    descriptions.push('um '+Math.abs(Number(body.delta))+' Prozentpunkte '+(delta>0?'heller':'dunkler'));
  }
  if (kelvin !== null) {
    if (kelvin <= 0) throw new Error('Nenne eine positive Farbtemperatur in Kelvin.');
    if (target.mirekMin && target.mirekMax) {
      const mirek=clamp(Math.round(1_000_000/kelvin),target.mirekMin,target.mirekMax);
      body.mirek=mirek;
      descriptions.push('etwa '+(Math.round(100_000/mirek)*10)+' Kelvin');
    } else if (target.color && /^(?:weiss|warmweiss|neutralweiss|kaltweiss|tageslichtweiss)$/.test(normalized(args.colorName ?? ''))) {
      // RGB-only devices can approximate a named white, but cannot promise a Kelvin setting.
      body.hex=kelvin<3300?'#FFD9AB':kelvin<5300?'#FFF1E0':'#FFFFFF';
      descriptions.push('Weißton angenähert');
    } else throw new Error('Dieses Hue-Ziel unterstützt keine einstellbare Farbtemperatur.');
    on ??= true;
  }
  if (args.hex !== null) {
    if (!target.color) throw new Error('Dieses Hue-Ziel unterstützt keine Farben.');
    if (!/^#[a-f\d]{6}$/iu.test(args.hex)) throw new Error('Diese Lichtfarbe ist ungültig.');
    body.hex=args.hex;
    const colorName = args.colorName?.trim();
    descriptions.push(colorName && /^[\p{L} -]{1,28}$/u.test(colorName) ? colorName : 'Farbe '+args.hex);
    on ??= true;
  }
  if (on !== null) {
    if (!on && descriptions.length) throw new Error('Soll das Licht aus sein oder neu eingestellt werden?');
    body.on=on;
    if (!descriptions.length) descriptions.push(on?'an':'aus');
  }
  if (!descriptions.length) throw new Error('Nenne eine Änderung für das Licht.');
  return {body,description:descriptions.join(', ')};
}

async function apply(args:HueCommand, target:HueTarget, request:HueRequest, current:()=>boolean):Promise<HueStep> {
  const {body,description} = state(args,target);
  if (!current()) throw new Error('Der Lichtauftrag wurde beendet.');
  const ack=await request<{ok:boolean}>('/hue/targets/'+encodeURIComponent(target.id)+'/state',
    {method:'POST',body:JSON.stringify(body)});
  if (ack?.ok !== true) throw new Error('Die Hue Bridge hat den Lichtbefehl nicht bestätigt.');
  return {changed:true,target,prompt:null,message:'Die Hue Bridge bestätigt '+hueLabel(target)+' – '+description+'.'};
}

export async function beginHue(args:HueCommand, transcript:string, request:HueRequest, current:()=>boolean, memory:HueMemory|null=null):Promise<HueStep> {
  const {targets}=await request<{targets:HueTarget[]}>('/hue/targets');
  if (!current()) throw new Error('Der Lichtauftrag wurde beendet.');
  if (!targets.length) throw new Error('An der Hue Bridge sind keine steuerbaren Lampen vorhanden.');
  const words = normalized(transcript);
  if (/\b(?:ausser|bis auf|mit ausnahme|mit ausnahme von)\b/u.test(words))
    throw new Error('Bitte nenne einen einzelnen Raum, eine Zone oder eine Lampe.');
  if (args.targetKind === 'all') {
    const qualified=targets.some(t=>t.kind!=='all' && (' '+words+' ').includes(' '+normalized(t.name)+' '));
    if (!explicitAll(words) || qualified || args.roomName || args.targetName && !explicitAll(normalized(args.targetName)))
      throw new Error('Bitte nenne einen Raum, eine Zone oder eine einzelne Lampe.');
    const homes=targets.filter(t=>t.kind==='all');
    if (homes.length!==1) throw new Error('Alle Lichter sind auf dieser Bridge nicht gemeinsam steuerbar.');
    return apply(args,homes[0],request,current);
  }
  const room = normalized(args.roomName ?? ''), query = normalized(args.targetName ?? '');
  const choices = targets.filter(t => t.kind!=='all' && (!args.targetKind || t.kind===args.targetKind)
    && (!room || t.kind==='light' && normalized(t.room ?? '')===room))
    .sort((a,b)=>hueLabel(a).localeCompare(hueLabel(b),'de') || a.id.localeCompare(b.id));
  // Only an explicitly named target is allowed to switch immediately, even in a one-lamp installation.
  const spoken = ' '+words+' ';
  const matches = query && spoken.includes(' '+query+' ') && (!room || spoken.includes(' '+room+' ')) ? choices.filter(t=>normalized(t.name)===query) : [];
  if (matches.length===1) return apply(args,matches[0],request,current);
  // Resolve only a spoken reference to the last acknowledged target. "Hier" needs a real room.
  const refersBack = /\b(?:dort|da|dasselbe licht|dieselbe lampe|denselben raum)\b/u.test(words) && !/\bhier\b/u.test(words);
  if (refersBack && !room && (!query || /^(?:dort|da|dasselbe licht|dieselbe lampe|denselben raum)$/u.test(query))
      && memory && hueMemoryFresh(memory) && !targets.some(t=>spoken.includes(' '+normalized(t.name)+' '))) {
    const previous=choices.find(t=>t.id===memory.target.id && t.name===memory.target.name
      && t.room===memory.target.room && t.kind===memory.target.kind && t.kind!=='all');
    if (previous) return apply(args,previous,request,current);
  }
  return ask(args,matches.length ? matches : choices,Boolean(query && !matches.length));
}

export async function replyHue(prompt:HuePrompt, answer:string, request:HueRequest, current:()=>boolean):Promise<HueStep> {
  const words=normalized(answer).replace(/^(?:ich meine |bitte )/u,'').replace(/ bitte$/u,'');
  if (/^(?:nein(?: danke)?|abbrechen|abbruch|stopp|keine[ns]? davon)$/u.test(words))
    return {changed:false,prompt:null,message:'In Ordnung, das Licht bleibt wie es ist.'};
  const number=words.match(/^(?:(?:nummer|die|der|das|den) )?([1-9]\d*|eins|zwei|drei|erste[nrs]?|zweite[nrs]?|dritte[nrs]?)$/u)?.[1];
  if (number) {
    const index = /^\d+$/.test(number)
      ? Number(number) - 1
      : [/^(eins|erste)/u, /^(zwei|zweite)/u, /^(drei|dritte)/u].findIndex(label => label.test(number));
    const choice=prompt.choices[index];
    if (choice) return apply(prompt.args,choice,request,current);
  }
  const short=words.replace(/^(?:die |den |das |der |im |in der )/u,'');
  const matches=prompt.choices.filter(t=>[t.name,hueLabel(t),t.room??'',(t.name+' '+(t.room??'')).trim()].some(n=>normalized(n)===short));
  if (matches.length===1) return apply(prompt.args,matches[0],request,current);
  if (!matches.length && !number) return {changed:false,prompt:null,message:'Keine passende Lichtauswahl erkannt.'};
  return ask(prompt.args,matches.length ? matches : prompt.choices);
}

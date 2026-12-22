import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {pathToFileURL} from 'node:url';

const {chromium} = await import(process.env.PLAYWRIGHT_MODULE
  ? pathToFileURL(process.env.PLAYWRIGHT_MODULE).href : 'playwright');
const url = new URL(process.argv[2] ?? 'http://127.0.0.1:5173');
assert.equal(url.hostname, '127.0.0.1', 'Run this test against a loopback dev server');
const speech = process.argv[3] ? (await readFile(process.argv[3])).toString('base64') : null;
const tts = Buffer.alloc(44 + 2 * 4800);
tts.write('RIFF'); tts.writeUInt32LE(tts.length-8,4); tts.write('WAVEfmt ',8);
tts.writeUInt32LE(16,16); tts.writeUInt16LE(1,20); tts.writeUInt16LE(1,22);
tts.writeUInt32LE(16000,24); tts.writeUInt32LE(32000,28); tts.writeUInt16LE(2,32);
tts.writeUInt16LE(16,34); tts.write('data',36); tts.writeUInt32LE(tts.length-44,40);
export const browser = await chromium.launch({channel:process.env.BROWSER_CHANNEL, headless:true,
  args:['--mute-audio','--autoplay-policy=no-user-gesture-required']});
export async function openFixture() {
  const context = await browser.newContext({serviceWorkers:'block',reducedMotion:'reduce'});
  await context.route('**/*', route => new URL(route.request().url()).origin === url.origin ? route.continue() : route.abort());
  await context.addInitScript(({tts,speech}) => {
    localStorage.setItem('dashbo_voice_live','false');
    localStorage.setItem('dashbo_token','synthetic-test');
    localStorage.setItem('dashbo_muso_enabled','0');
    const qa = window.qa = {captures:[],tracks:[],overlaps:0,commands:[],speechTimes:[],deletes:0, queue:[], failTts:false};
    qa.live = () => qa.tracks.filter(t => t.readyState === 'live').length;
    navigator.mediaDevices.getUserMedia = async () => {
      if (qa.live()) qa.overlaps++;
      qa.captures.push(performance.now());
      if (qa.microphoneError) throw new DOMException('Synthetic microphone failure',qa.microphoneError);
      if (qa.delayReply && qa.captures.length === 2) await new Promise(resolve => {qa.releaseMicrophone = resolve;});
      const audio = new AudioContext(), out = audio.createMediaStreamDestination();
      await audio.resume();
      qa.speak = async () => {
        const src = audio.createBufferSource();
        src.buffer = await audio.decodeAudioData(Uint8Array.from(atob(speech), x=>x.charCodeAt(0)).buffer);
        src.connect(out); src.start();
        return src.buffer.duration;
      };
      for (const track of out.stream.getTracks()) {
        qa.tracks.push(track);
        const stop = track.stop.bind(track);
        track.stop = () => {
          if (track.readyState === 'ended') return;
          stop(); if(audio.state !== 'closed') void audio.close();
        };
      }
      return out.stream;
    };
    window.isTauri = true;
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {unregisterListener(){}};
    window.__TAURI_INTERNALS__ = {metadata:{currentWindow:{label:'main'}},transformCallback:()=>0,invoke:async(command,{path,method,body}={}) => {
      if (command === 'plugin:window|is_fullscreen' || command === 'plugin:window|is_maximized') return false;
      if (!path) return {};
      if (path === '/auth/me') return {id:4,isAdmin:true,calendarId:1,email:'fixture@example.invalid',name:'Test'};
      if (path === '/desktop/voice/config') return {configured:true};
      if (path === '/desktop/voice/live') {
        qa.liveVoice = body.voice;
        const peer = qa.peer = new RTCPeerConnection();
        peer.ondatachannel = ({channel}) => {
          qa.channel = channel;
          qa.results = [];
          channel.onmessage = ({data}) => qa.results.push(JSON.parse(data));
          channel.onopen = () => channel.send(JSON.stringify({type:'session.started'}));
        };
        await peer.setRemoteDescription({type:'offer',sdp:body.sdp});
        await peer.setLocalDescription(await peer.createAnswer());
        if (peer.iceGatheringState !== 'complete') await new Promise(resolve => {
          peer.onicegatheringstatechange = () => { if (peer.iceGatheringState === 'complete') resolve(); };
        });
        return {sdp:peer.localDescription.sdp};
      }
      if (path === '/desktop/voice/command') {
        qa.commands.push(body);
        if (!qa.queue.length) throw Error('Unexpected follow-up');
        return {transcript:'Test', action:qa.queue.shift()};
      }
      if (path === '/desktop/voice/speak') {
        if (qa.failTts) throw Error('Fixture: no output');
        qa.speechTimes.push(performance.now());
        return {audio:tts,mime:'audio/wav'};
      }
      if (path === '/outlook/dashbohub') return {linked:true,calendarId:1};
      if (path === '/outlook/connections') return [];
      if (path === '/desktop/tasks') return {project:null,drafts:[],canManage:false,profileId:4};
      if (path === '/settings') return {images:[],backgroundRotateImages:[],todoEnabled:false,newsEnabled:false,holidaysEnabled:false};
      if (path.includes('/todos')) return {items:[],listNames:[]};
      if (path.includes('/scribbles')) return {scribbles:[]};
      if (path.startsWith('/events')) {
        if (method === 'DELETE') {qa.deletes++;return {};}
        return path.includes('fresh=1') ? [{id:1,occurrenceId:'1:fixture',source:'dashbo',title:'Termin',
          startAt:'2026-10-30T17:00:00Z',endAt:null,recurrence:null,updatedAt:'2026-10-02T11:00:00Z',persons:[]}] : [];
      }
      if (path.includes('/holidays') || path.includes('/persons') || path.includes('/tags')) return [];
      return {};
    }};
  },{tts:tts.toString('base64'),speech});
  const page = await context.newPage();
  page.setDefaultTimeout(18000);
  const errors = [];
  page.on('pageerror',e=>errors.push(e.message));
  const question = {name:'clarify',args:{question:'Welchen Tag meinst du?'}};
  const completed = {name:'read_calendar_day',args:{date:'2026-10-30'}};
  const change = {name:'propose_calendar_change',args:{operation:'delete',title:'Termin',date:'2026-10-30',
    time:null,newDate:null,newTime:null,scope:null}};
  const button = name => page.getByRole('button',{name,exact:true});
  const wait = predicate => page.waitForFunction(predicate);
  async function openMicrophone(actions, {live = false, failTts = false, autoSend = true, delayReply = false, microphoneError = null} = {}) {
    await page.goto(url.href);
    try { await page.locator('[data-voice-phase=ready]').first().waitFor({state:'attached'}); }
    catch (e) { throw new Error(`Dashboard microphone unavailable at ${page.url()}: ${errors.join('; ')} ${(await page.locator('body').innerText()).slice(0,320)}`,{cause:e}); }
    await page.evaluate(({actions,live,autoSend,failTts,delayReply,microphoneError})=>{
      localStorage.setItem('dashbo_voice_live',String(live));
      qa.queue.push(...actions);
      qa.failTts = failTts;
      qa.delayReply = delayReply;
      qa.microphoneError = microphoneError;
      localStorage.setItem('dashbo_voice_auto_send',String(autoSend));
    },{actions,live,autoSend,failTts,delayReply,microphoneError});
    await button('Sprachsteuerung starten').click();
  }
  async function startRecording(actions, options) {
    await openMicrophone(actions, options);
    await button('Aufnahme beenden').waitFor();
  }
  return {context, page, errors, openMicrophone, startRecording, button, wait, question, completed, change, speech};
}

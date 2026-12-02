// node tests/browser/voice-pcm.mjs http://127.0.0.1:5173 path/to/synthetic-speech.wav
import assert from 'node:assert/strict';
import {browser, openFixture} from './voice-fixture.mjs';

// Compare 10 ms RMS envelopes so silence, an unrelated tone, and a wrongly
// clocked recording fail even when the file happens to have a valid WAV header.
function envelope(samples) {
  const result = [];
  for (let i=0; i+160<=samples.length; i+=160) {
    let sum = 0;
    for (let j=i; j<i+160; j++) sum += samples[j] ** 2;
    result.push(Math.sqrt(sum/160));
  }
  return result;
}

function wavEnvelope(command) {
  assert.equal(command.format,'wav');
  const wav = Buffer.from(command.audio,'base64');
  assert.equal(wav.toString('ascii',0,4),'RIFF');
  assert.equal(wav.toString('ascii',8,16),'WAVEfmt ');
  assert.equal(wav.readUInt32LE(4),wav.length-8);
  assert.equal(wav.readUInt32LE(16),16);
  assert.equal(wav.readUInt16LE(20),1,'PCM');
  assert.equal(wav.readUInt16LE(22),1,'mono');
  assert.equal(wav.readUInt32LE(24),16000);
  assert.equal(wav.readUInt32LE(28),32000);
  assert.equal(wav.readUInt16LE(32),2);
  assert.equal(wav.readUInt16LE(34),16);
  assert.equal(wav.toString('ascii',36,40),'data');
  assert.equal(wav.readUInt32LE(40),wav.length-44);
  assert.equal(wav.length % 2,0);
  return envelope(Array.from({length:(wav.length-44)/2},(_,i)=>wav.readInt16LE(44+2*i)/32768));
}

function assertRecordedSpeech(recorded, reference) {
  const threshold = Math.max(...reference)*0.035;
  const last = reference.findLastIndex(level=>level > threshold);
  const spoken = reference.slice(reference.findIndex(level=>level > threshold),last+1);
  assert.ok(spoken.length >= 15 && threshold>0.0001,'provide a synthetic spoken phrase');
  let best = 0;
  const refPower = spoken.reduce((sum,value)=>sum+value*value,0);
  for (let offset=0; offset+spoken.length<=recorded.length; offset++) {
    let inner = 0, power = 0;
    for (let i=0; i<spoken.length; i++) {
      inner += spoken[i]*recorded[offset+i];
      power += recorded[offset+i]**2;
    }
    if (power>0) best = Math.max(best,inner/Math.sqrt(power*refPower));
  }
  assert.ok(best>0.90,`Recording does not match the synthetic speech (envelope similarity ${best.toFixed(3)})`);
}

try {
  const permissions = await openFixture();
  try {
    for (const [microphoneError,message] of [
      ['NotAllowedError','Der Mikrofonzugriff wurde nicht erlaubt.'],
      ['NotFoundError','Es wurde kein Mikrofon gefunden.'],
      ['NotReadableError','Das Mikrofon konnte nicht geöffnet werden. Prüfe das Eingabegerät in den Sound-Einstellungen.']
    ]) {
      await permissions.openMicrophone([],{microphoneError});
      await permissions.page.getByText(message,{exact:true}).waitFor();
      assert.deepEqual(await permissions.page.evaluate(()=>[qa.captures.length,qa.tracks.length,qa.commands.length]),[1,0,0]);
    }
    assert.deepEqual(permissions.errors,[]);
    console.log('Permission denied, missing input and busy device show distinct errors; one attempt and zero uploads each.');
  } finally { await permissions.context.close(); }
  for (const mode of ['unavailable','unsupported','constructor-error','start-error','native','linux']) {
    const {context,page,errors,startRecording,button,wait,question,completed,speech} = await openFixture();
    assert.ok(speech,'Pass a generated speech WAV as the second argument');
    await context.addInitScript(mode=>{
      Object.defineProperty(navigator,'platform',{configurable:true,value:mode === 'linux' ? 'Linux x86_64' : 'Win32'});
      if (mode === 'native' || mode === 'linux') return;
      if (mode === 'unavailable') {
        Object.defineProperty(window,'MediaRecorder',{configurable:true,value:undefined});
      } else {
        class NoEncoder {
          static isTypeSupported() { return mode !== 'unsupported'; }
          constructor() {
            if (mode === 'constructor-error') throw new DOMException('Synthetic encoder unavailable','NotSupportedError');
            this.state = 'inactive';
          }
          start() { throw new DOMException('Synthetic encoder unavailable','NotSupportedError'); }
        }
        Object.defineProperty(window,'MediaRecorder',{configurable:true,value:NoEncoder});
      }
    },mode);
    try {
      const autoSend = mode === 'unsupported';
      const followup = autoSend || mode === 'unavailable';
      await startRecording(followup ? [question,completed] : [completed],{autoSend});
      const decode = data => page.evaluate(async data=>{
        const decoder = new OfflineAudioContext(1,1,16000);
        const buffer = await decoder.decodeAudioData(Uint8Array.from(atob(data),c=>c.charCodeAt(0)).buffer);
        return Array.from(buffer.getChannelData(0));
      },data);
      const reference = envelope(await decode(speech));
      for (let turn=1; turn<=(followup ? 2 : 1); turn++) {
        const send = button(turn===1 ? 'Aufnahme beenden' : 'Antwort senden');
        await send.waitFor();
        const duration = await page.evaluate(()=>qa.speak());
        if (!autoSend) {
          await page.waitForTimeout(duration*1000+160);
          assert.equal(await page.evaluate(()=>qa.commands.length),turn-1);
          await send.click();
        }
        await page.waitForFunction(count=>qa.commands.length===count,turn);
        const command = await page.evaluate(()=>qa.commands.at(-1));
        if (mode === 'native') {
          assert.ok(['webm','ogg','mp4'].includes(command.format),'working encoder must keep its native format');
          assertRecordedSpeech(envelope(await decode(command.audio)),reference);
        } else assertRecordedSpeech(wavEnvelope(command),reference);
      }
      const count = followup ? 2 : 1;
      await page.waitForTimeout(650);
      assert.deepEqual(await page.evaluate(()=>[qa.captures.length,qa.tracks.length,qa.live(),qa.commands.length,qa.overlaps]),[count,count,0,count,0]);
      await startRecording([completed],{autoSend:false});
      await page.evaluate(()=>qa.speak());await page.keyboard.press('Escape');
      await wait(()=>qa.live()===0);
      assert.deepEqual(await page.evaluate(()=>[qa.captures.length,qa.tracks.length,qa.commands.length]),[1,1,0]);
      if (mode === 'unavailable' || mode === 'native') {
        await startRecording([completed],{autoSend:false});await page.evaluate(()=>qa.speak());
        await page.waitForTimeout(180);
        await page.evaluate(()=>{
          const track=qa.tracks[0];track.stop();track.dispatchEvent(new Event('ended'));
        });
        await page.locator('[data-voice-phase=ready]').first().waitFor({state:'attached'});
        await page.waitForTimeout(250);
        assert.deepEqual(await page.evaluate(()=>[qa.captures.length,qa.live(),qa.commands.length]),[1,0,0]);
      }
      assert.deepEqual(errors,[]);
      console.log(`Voice recording passed: ${mode}, ${autoSend ? 'automatic' : 'manual'}${followup ? ' including spoken follow-up' : ''}, cancel.`);
    } finally { await context.close(); }
  }
} finally { await browser.close(); }

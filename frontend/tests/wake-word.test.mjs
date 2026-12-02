import assert from 'node:assert/strict';
import {after, test} from 'node:test';
import {fileURLToPath} from 'node:url';
import {createServer} from 'vite';
import {mockIPC} from '@tauri-apps/api/mocks';

const server = await createServer({
  configFile:false, root:fileURLToPath(new URL('../', import.meta.url)), appType:'custom',
  server:{middlewareMode:true, hmr:false, ws:false, watch:null}, optimizeDeps:{noDiscovery:true}
});
after(() => server.close());
const {listenForWakeWord, recordWakeWordSample} = await server.ssrLoadModule('/src/lib/wakeWord.ts');
const tick = () => new Promise(resolve => setImmediate(resolve));
async function until(predicate) {
  for (let i = 0; i < 80 && !predicate(); i++) await tick();
  assert.ok(predicate());
}

function fixture(process = () => ({detected:false})) {
  globalThis.window = {};
  globalThis.localStorage = {getItem: () => 'test'};
  const paths = [];
  mockIPC(async (command, {path, body}) => {
    paths.push(path);
    assert.equal(command, 'desktop_request');
    if (path === '/desktop/wakeword/start') return {sessionId:'session'};
    if (path === '/desktop/wakeword/process') {
      assert.equal(body.sessionId, 'session');
      return process(body.pcm);
    }
    assert.equal(path, '/desktop/wakeword/stop');
  });
  let node, stopped = false, closed = false;
  const track = Object.assign(new EventTarget(), {stop(){stopped = true;}});
  const stream = {getTracks:() => [track], getAudioTracks:() => [track]};
  Object.defineProperty(navigator, 'mediaDevices', {configurable:true, value:{getUserMedia:async () => stream}});
  globalThis.AudioContext = class {
    audioWorklet = {addModule:async () => {}};
    async resume() {}
    async close() { closed = true; }
    createMediaStreamSource() { return {connect: n => {node = n;}, disconnect(){}}; }
  };
  globalThis.AudioWorkletNode = class { port = {postMessage(){}, close(){}}; disconnect() {} };
  return {
    paths, track, ready:() => Boolean(node), stopped:() => stopped, closed:() => closed,
    frame(value) { node.port.onmessage?.({data:{message:'AUDIO_FRAME', data:new Float32Array(512).fill(value).buffer}}); }
  };
}

test('one continuous command retains the bounded pre-roll and audio arriving during detection, in order', async () => {
  let confirm, batch = 0, capture;
  const f = fixture(() => ++batch === 5 ? new Promise(resolve => {confirm = resolve;}) : {detected:false});
  const controller = new AbortController();
  const listener = listenForWakeWord(controller.signal, c => {capture = c;}, assert.fail);
  await until(f.ready);
  for (let i = 1; i <= 15; i++) {
    f.frame(i / 32);
    if (i % 3 === 0) await tick();
  }
  await until(() => confirm);
  f.frame(16/32);
  confirm({detected:true, matchedAt:640}); // inside frame 14, frame 15 is already command audio
  await listener;
  controller.abort();
  assert.deepEqual(capture.pendingSpeech.map(frame => frame[0]), [15,16].map(i => Math.round(i/32 * 32767)));
  const live = [];
  capture.onFrame(frame => live.push(frame[0]));
  f.frame(17/32);
  assert.deepEqual(live, [Math.round(17/32 * 32767)]);
  assert.equal(f.stopped(), false);
  const recording = capture.finish();
  const wav = new DataView(await recording.arrayBuffer());
  assert.equal(recording.type, 'audio/wav');
  assert.equal(wav.getUint32(24, true), 16000);
  assert.equal(wav.getUint32(40, true), 13 * 512 * 2);
  for (let i = 0; i < 13; i++) assert.equal(wav.getInt16(44 + i * 1024, true), Math.round((i + 5) / 32 * 32767));
  assert.equal(f.stopped(), true);
  assert.equal(f.closed(), false); // caller reuses the context for speech output
  await capture.context.close();
});

test('cancelling while native recognition is in flight releases the microphone and ignores a late hit', async () => {
  let confirm;
  const f = fixture(() => new Promise(resolve => {confirm = resolve;}));
  const controller = new AbortController();
  const listener = listenForWakeWord(controller.signal, assert.fail, assert.fail);
  await until(f.ready);
  for (let i = 0; i < 3; i++) f.frame(.1);
  await until(() => confirm);
  controller.abort();
  confirm({detected:true});
  await listener;
  await tick();
  assert.equal(f.stopped(), true);
  assert.equal(f.closed(), true);
  assert.equal(f.paths.filter(path => path.endsWith('/stop')).length, 1);
});

test('enrollment releases the mic after 2.4 seconds, trims waiting time and rejects silence', async () => {
  for (const audible of [true, false]) {
    const f = fixture();
    let recording = false;
    const sample = recordWakeWordSample(new AbortController().signal, () => {recording = true;});
    await until(() => recording);
    for (let i = 0; i < 75; i++) f.frame(audible && i >= 10 && i < 30 ? .12 : 0);
    if (audible) assert.equal((await sample).length, 24 * 512);
    else await assert.rejects(sample, /leise|kurz/);
    assert.equal(f.stopped(), true);
    assert.equal(f.closed(), true);
    assert.deepEqual(f.paths, []);
  }
});

test('a permission grant arriving after enrollment was cancelled releases the late track', async () => {
  const f = fixture();
  const getMedia = navigator.mediaDevices.getUserMedia;
  let grant;
  navigator.mediaDevices.getUserMedia = () => new Promise(resolve => {grant = () => resolve(getMedia());});
  const controller = new AbortController();
  const sample = recordWakeWordSample(controller.signal, assert.fail);
  await until(() => grant);
  controller.abort();
  await assert.rejects(sample, {name:'AbortError'});
  grant();
  await until(f.stopped);
  assert.equal(f.ready(), false);
});

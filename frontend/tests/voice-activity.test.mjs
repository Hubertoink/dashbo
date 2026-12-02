import assert from 'node:assert/strict';
import {after, test} from 'node:test';
import {fileURLToPath} from 'node:url';
import {createServer} from 'vite';

// Keep the clock, worklet wiring, buffering and cancellation in the production
// monitor; supply deterministic classifier output without a physical microphone.
const runtime = 'onnxruntime-web/wasm', modelModule = '@ricky0123/vad-web/dist/models/silero';
const server = await createServer({
  configFile:false, root:fileURLToPath(new URL('../', import.meta.url)), appType:'custom',
  server:{middlewareMode:true, hmr:false, ws:false, watch:null}, optimizeDeps:{noDiscovery:true},
  resolve:{alias:{[runtime]:'virtual:test-ort', [modelModule]:'virtual:test-silero'}},
  plugins:[{
    name:'fixture-speech-model',
    resolveId(id) { if (id.startsWith('virtual:test-')) return '\0' + id; },
    load(id) {
      if (id === '\0virtual:test-ort') return 'export const env = {wasm:{}}';
      if (id === '\0virtual:test-silero') return 'export const Silero = {new: () => globalThis.fixtureModel}';
    }
  }]
});
const {monitorSpeech} = await server.ssrLoadModule('/src/lib/voiceActivity.ts');
after(() => server.close());
globalThis.window = {location:{href:'http://127.0.0.1/'}};
const tick = () => new Promise(resolve => setImmediate(resolve));
async function until(predicate) {
  const end = Date.now() + 1500;
  while (!predicate() && Date.now() < end) await tick();
  assert.ok(predicate());
}

function fixture(capture) {
  const received = [], decisions = [], progress = [];
  let disconnected = false, released = 0, failures = 0, node, resolveModel;
  const context = {audioWorklet:{addModule:async file => assert.equal(file, '/voice-vad/vad.worklet.bundle.min.js')}};
  globalThis.AudioWorkletNode = class {
    port = {postMessage(){}, close(){}};
    disconnect() {}
  };
  const source = {connect(n){node=n;}, disconnect(n){assert.equal(n,node); disconnected=true;}};
  globalThis.fixtureModel = new Promise(resolve => {resolveModel=resolve;});
  const listener = monitorSpeech(context, source, {
    progress: value => progress.push(value), end: result => decisions.push(result), unavailable: () => failures++
  }, capture);
  return {
    listener, decisions, progress, received,
    get disconnected(){return disconnected;}, get released(){return released;}, get failures(){return failures;},
    load(process = frame => ({isSpeech:frame[0]})) {
      resolveModel({process: frame => { received.push(frame[0]); return process(frame); },release:async()=>{released++;}});
    },
    frame(probability){node.port.onmessage?.({data:{message:'AUDIO_FRAME',data:new Float32Array([probability]).buffer}});}
  };
}

test('a cold classifier receives the earliest worklet frames in order and sends once', async () => {
  const f = fixture();
  await f.listener.ready;
  for (const p of [1,1,1,...Array(47).fill(0)]) f.frame(p);
  assert.deepEqual(f.received,[]);
  f.load();
  await until(() => f.decisions.length > 0);
  assert.deepEqual(f.decisions,['send']);
  assert.equal(f.received.length,50);
  assert.equal(f.progress.at(-1),1);
  f.frame(0);
  f.listener.stop();
  assert.equal(f.released,1);
  assert.equal(f.disconnected,true);
});

test('a short command entirely inside wake recognition latency reaches the pause detector', async () => {
  let frames;
  const capture = {
    pendingSpeech: [1, 1, 1].map(() => new Int16Array(512).fill(24576)),
    onFrame(handler) { frames = handler; return () => { frames = null; }; }
  };
  const f = fixture(capture);
  // The command is already over at handoff. Only silence follows it.
  for (let i = 0; i < 47; i++) frames(new Int16Array(512));
  f.load();
  await until(() => f.decisions.length > 0);
  assert.deepEqual(f.received, [0.75, 0.75, 0.75, ...Array(47).fill(0)]);
  assert.deepEqual(f.decisions, ['send']);
  assert.equal(frames, null);
});

test('cancellation during inference releases the session once, without an endpoint or fallback', async () => {
  const f = fixture();
  let resolveFrame;
  f.load(() => new Promise(resolve => {resolveFrame=resolve;}));
  await f.listener.ready;
  await tick();
  f.frame(1);
  await until(() => resolveFrame);
  f.listener.stop();
  assert.equal(f.released,0);
  resolveFrame({isSpeech:1});
  await tick();
  assert.deepEqual(f.decisions,[]);
  assert.equal(f.released,1);
  assert.equal(f.failures,0);
});

test('a local inference error disconnects observation and calls the manual fallback only once', async () => {
  const f=fixture();
  f.load(async()=>{throw new Error('test classifier failed');});
  await f.listener.ready;
  await tick();
  f.frame(1);
  await until(() => f.failures > 0);
  f.frame(1);
  assert.deepEqual(f.decisions,[]);
  assert.equal(f.failures,1);
  assert.equal(f.released,1);
  assert.equal(f.disconnected,true);
});

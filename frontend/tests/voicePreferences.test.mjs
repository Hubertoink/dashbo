import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';
import { readLiveVoice, saveLiveVoice, readVoiceAutoSend, saveVoiceAutoSend, readWakeWordEnabled, saveWakeWordEnabled, wakeWordPreferenceEvent } from '../src/lib/voicePreferences.ts';

const original = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
const originalWindow = Object.getOwnPropertyDescriptor(globalThis, 'window');
afterEach(() => {
  if (original) Object.defineProperty(globalThis, 'localStorage', original);
  else delete globalThis.localStorage;
  if (originalWindow) Object.defineProperty(globalThis, 'window', originalWindow);
  else delete globalThis.window;
});

test('live voice defaults to Nuri and retains the selected voice', () => {
  const values = new Map();
  Object.defineProperty(globalThis, 'localStorage', {configurable:true, value:{
    getItem:key => values.get(key), setItem:(key, value) => values.set(key, value)
  }});
  assert.equal(readLiveVoice(), 'nuri');
  saveLiveVoice('juni');
  assert.equal(readLiveVoice(), 'juni');
  assert.throws(() => saveLiveVoice('unknown'));
  assert.equal(readLiveVoice(), 'juni');
});

test('wake word requires explicit opt-in for each profile and notifies the dashboard after saving', () => {
  const entries = new Map();
  const window = new EventTarget();
  Object.defineProperty(globalThis, 'window', {configurable:true, value:window});
  Object.defineProperty(globalThis, 'localStorage', {configurable:true, value:{
    getItem:key => entries.get(key) ?? null, setItem:(key, value) => entries.set(key, value)
  }});
  const changes = [];
  window.addEventListener(wakeWordPreferenceEvent, event => {
    changes.push([event.detail.profileId, event.detail.enabled, readWakeWordEnabled(event.detail.profileId)]);
  });
  assert.equal(readWakeWordEnabled('1'), false);
  saveWakeWordEnabled('1', true);
  assert.equal(readWakeWordEnabled('2'), false);
  saveWakeWordEnabled('1', false);
  assert.deepEqual(changes, [['1', true, true], ['1', false, false]]);
  entries.set('dashbo_voice_wake_word:2', '1');
  assert.equal(readWakeWordEnabled('2'), false);
  assert.throws(() => saveWakeWordEnabled('', true), /aktive Profil/);
});

test('an inaccessible preference never starts the microphone or reports a successful save', () => {
  Object.defineProperty(globalThis, 'localStorage', {configurable:true, get() { throw new Error('Storage unavailable'); }});
  assert.equal(readWakeWordEnabled('1'), false);
  assert.throws(() => saveWakeWordEnabled('1', true), /Storage unavailable/);
});

test('auto-send defaults to enabled and reads the last saved device setting', () => {
  const entries = new Map();
  Object.defineProperty(globalThis, 'localStorage', {configurable: true, value: {
    getItem: key => entries.get(key) ?? null,
    setItem: (key, value) => entries.set(key, value)
  }});
  assert.equal(readVoiceAutoSend(), true);
  assert.equal(entries.size, 0);
  saveVoiceAutoSend(false);
  assert.equal(readVoiceAutoSend(), false);
  saveVoiceAutoSend(true);
  assert.equal(readVoiceAutoSend(), true);
});

test('unavailable storage preserves the default and exposes save errors to the draft', () => {
  Object.defineProperty(globalThis, 'localStorage', {configurable: true, get() { throw new Error('Storage unavailable'); }});
  assert.equal(readVoiceAutoSend(), true);
  assert.throws(() => saveVoiceAutoSend(false), /Storage unavailable/);
});

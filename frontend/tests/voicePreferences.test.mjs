import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';
import { readVoiceAutoSend, saveVoiceAutoSend } from '../src/lib/voicePreferences.ts';

const original = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
afterEach(() => {
  if (original) Object.defineProperty(globalThis, 'localStorage', original);
  else delete globalThis.localStorage;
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

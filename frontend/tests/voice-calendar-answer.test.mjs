import assert from 'node:assert/strict';
import test from 'node:test';
import { matchSpokenCalendarAnswer, isBinaryClarification } from '../src/lib/voiceCalendarAnswer.ts';

test('only an unqualified spoken confirmation can apply the pending change', () => {
  const prompt = {kind: 'confirm'};
  assert.equal(matchSpokenCalendarAnswer('Ja, bitte!', prompt), 'yes');
  assert.equal(matchSpokenCalendarAnswer('Nein, danke.', prompt), 'no');
  for (const phrase of ['Ja, aber nur am Dienstag', 'Ich weiß nicht', 'den ersten', 'nicht bestätigen']) {
    assert.equal(matchSpokenCalendarAnswer(phrase, prompt), null);
  }
});

test('spoken selections are restricted to the displayed choices', () => {
  const prompt = {kind:'choose', choices:[{id:'occurrence', label:'Nur diesen Termin'},{id:'series', label:'Die ganze Serie'}]};
  assert.equal(matchSpokenCalendarAnswer('den zweiten bitte', prompt),'series');
  assert.equal(matchSpokenCalendarAnswer('nur diesen Termin', prompt),'occurrence');
  assert.equal(matchSpokenCalendarAnswer('alle Vorkommen', prompt),'series');
  assert.equal(matchSpokenCalendarAnswer('die dritte', prompt),null);
  assert.equal(matchSpokenCalendarAnswer('Ja', prompt),null);
  assert.equal(isBinaryClarification('Meinst du Freitag?'),true);
  assert.equal(isBinaryClarification('Meinst du Freitag oder Samstag?'),false);
  assert.equal(isBinaryClarification('Welchen Tag meinst du?'),false);
});

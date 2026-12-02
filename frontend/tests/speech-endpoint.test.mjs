import assert from 'node:assert/strict';
import {test} from 'node:test';
import {SpeechEndpoint} from '../src/lib/speechEndpoint.ts';

function frames(turn, count, probability) {
  return Array.from({length: count}, () => turn.push(probability)).filter(Boolean);
}

test('eight seconds of silence or isolated noise end without sending', () => {
  for (const noisy of [false, true]) {
    const turn = new SpeechEndpoint();
    for (let frame = 0; frame < 249; frame++) {
      assert.equal(turn.push(noisy && frame % 12 === 0 ? 0.9 : 0.04), undefined);
    }
    assert.equal(turn.heard, false);
    assert.equal(turn.push(0.01), 'discard');
    assert.deepEqual(frames(turn, 50, 0.95), []);
  }
});

test('a short word is enough and a continuous pause sends exactly once', () => {
  const turn = new SpeechEndpoint();
  frames(turn, 3, 0.87);
  assert.equal(turn.heard, true);
  assert.deepEqual(frames(turn, 46, 0.02), []); // 1472 ms
  assert.ok(turn.progress > 0.95);
  assert.equal(turn.push(0.02), 'send'); // 1504 ms, the first complete frame after 1.5 s
  assert.deepEqual(frames(turn, 100, 0.02), []);
});

test('an intermediate pause is reset when speech resumes, including near the initial deadline', () => {
  const turn = new SpeechEndpoint();
  frames(turn, 249, 0.02);
  assert.deepEqual(frames(turn, 3, 0.9), []);
  assert.equal(turn.heard, true);
  frames(turn, 40, 0.02);
  assert.ok(turn.progress > 0.8);
  turn.push(0.75);
  assert.equal(turn.progress, 0);
  assert.deepEqual(frames(turn, 46, 0.02), []);
  assert.equal(turn.push(0.02), 'send');
});

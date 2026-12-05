import assert from 'node:assert/strict';
import {browser, openFixture} from './voice-fixture.mjs';

const {page, context, button, wait, errors} = await openFixture();
const origin = process.argv[2] ?? 'http://127.0.0.1:5173';
try {
  await context.addInitScript(() => {
    navigator.mediaDevices.enumerateDevices = async () => ['desk', 'headset'].map(deviceId => ({
      kind:'audioinput', deviceId, label:deviceId === 'desk' ? 'Tischmikrofon' : 'Headset'
    }));
  });
  await page.goto(new URL('/settings', origin).href);
  const select = page.getByRole('combobox', {name:'Mikrofon', exact:true});
  await select.waitFor();
  await page.evaluate(() => {
    const media = navigator.mediaDevices;
    const capture = media.getUserMedia.bind(media);
    qa.inputs = [];
    media.getUserMedia = async constraints => {
      qa.inputs.push(constraints.audio.deviceId?.exact ?? '');
      return capture(constraints);
    };
  });
  assert.equal(await page.evaluate(() => qa.live()), 0);
  await select.selectOption('desk');
  await button('Mikrofon testen').click();
  await page.getByText('Sprich ins Mikrofon und beobachte den Pegel.').waitFor();
  assert.equal(await page.getByRole('meter').getAttribute('aria-valuenow'), '0');
  // Feed a tone through a real Web Audio graph to exercise the analyser.
  await page.evaluate(() => {
    const audio = new AudioContext(), out = audio.createMediaStreamDestination();
    const tone = audio.createOscillator();
    tone.connect(out);
    tone.start();
    navigator.mediaDevices.getUserMedia = async constraints => {
      qa.inputs.push(constraints.audio.deviceId.exact);
      qa.tracks.push(...out.stream.getTracks());
      await audio.resume();
      return out.stream;
    };
  });
  await select.selectOption('headset');
  await wait(() => Number(document.querySelector('[role=meter]').getAttribute('aria-valuenow')) > 0);
  assert.deepEqual(await page.evaluate(() => [qa.live(), qa.inputs, qa.commands.length]), [1, ['desk','headset'], 0]);
  await button('Test beenden').click();
  assert.equal(await page.evaluate(() => qa.live()), 0);
  assert.equal(await page.getByRole('meter').getAttribute('aria-valuenow'), '0');
  assert.equal(await page.evaluate(() => localStorage.getItem('dashbo_voice_microphone')), null);
  await page.getByRole('button', {name:/Änderungen speichern/}).click();
  await wait(() => localStorage.getItem('dashbo_voice_microphone') === 'headset');
  await page.reload();
  assert.equal(await select.inputValue(), 'headset');
  await page.evaluate(() => {
    const capture = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
    navigator.mediaDevices.getUserMedia = async constraints => {
      const stream = await capture(constraints);
      await new Promise(resolve => { qa.release = resolve; });
      return stream;
    };
  });
  await button('Mikrofon testen').click();
  await wait(() => !!qa.release);
  await button('Test beenden').click();
  await page.evaluate(() => qa.release());
  await wait(() => qa.live() === 0);
  await page.goto(origin);
  await button('Sprachsteuerung starten').waitFor();
  await page.evaluate(() => {
    const capture = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
    navigator.mediaDevices.getUserMedia = constraints => {
      qa.input = constraints.audio.deviceId?.exact;
      return capture(constraints);
    };
  });
  await button('Sprachsteuerung starten').click();
  await button('Aufnahme beenden').waitFor();
  assert.equal(await page.evaluate(() => qa.input), 'headset');
  await page.goto(new URL('/settings', origin).href);
  await select.selectOption('');
  await page.evaluate(() => {
    const capture = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
    navigator.mediaDevices.getUserMedia = constraints => {
      qa.defaultInput = !('deviceId' in constraints.audio);
      return capture(constraints);
    };
    qa.microphoneError = 'NotAllowedError';
  });
  await button('Mikrofon testen').click();
  await page.getByText('Der Mikrofonzugriff wurde nicht erlaubt.', {exact:true}).waitFor();
  assert.deepEqual(await page.evaluate(() => [qa.defaultInput, qa.live(), qa.commands.length]), [true,0,0]);
  await page.evaluate(() => { qa.microphoneError = null; });
  await button('Mikrofon testen').click();
  await page.getByText('Sprich ins Mikrofon und beobachte den Pegel.').waitFor();
  await button('Test beenden').click();
  assert.deepEqual(errors, []);
  console.log('Verified device selection, live level, save, command input, system default, permission retry and late capture cleanup.');
} finally {
  await context.close();
  await browser.close();
}

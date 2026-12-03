// Start the frontend dev server and run: node tests/browser/voice-followup.mjs http://127.0.0.1:5173
// Supply an optional generated speech WAV as the second argument to also exercise Silero's send path.
import assert from 'node:assert/strict';
import {browser, openFixture} from './voice-fixture.mjs';

const {page,errors,startRecording,button,wait,question,completed,change,speech} = await openFixture();
try {
  async function begin(actions, options) {
    await startRecording(actions, options);
    const mic = button('Aufnahme beenden');
    assert.equal((await mic.innerText()).trim(),'');
    if (options?.autoSend !== false) {
      const ring = await mic.locator('.pause-ring').boundingBox(), wave = await mic.locator('.wave').boundingBox();
      assert.ok(ring.x + ring.width <= wave.x && Math.abs(ring.y + ring.height/2 - wave.y - wave.height/2) < 2);
      assert.ok((await mic.boundingBox()).height <= 50);
    }
    await page.waitForTimeout(150);
    await button('Aufnahme beenden').click();
  }
  await begin([question]);
  await button('Antwort senden').waitFor();
  assert.ok(await page.evaluate(()=>qa.captures[1]-qa.speechTimes[0]>=470),'opened before playback and output drain completed');
  await page.getByText('Keine Sprache erkannt.').waitFor();
  assert.deepEqual(await page.evaluate(()=>[qa.live(),qa.commands.length,qa.captures.length]),[0,1,2]);
  assert.equal(await page.locator('[data-voice-response]').count(),0);

  const noCommand = {name:'no_command',args:{}};
  await begin([noCommand]);
  await page.getByText('Kein Sprachauftrag erkannt.').waitFor();
  assert.deepEqual(await page.evaluate(()=>[qa.live(),qa.captures.length,qa.speechTimes.length]),[0,1,0]);

  await begin([question,noCommand]);
  await button('Antwort senden').click();
  await page.getByText('Kein Sprachauftrag erkannt.').waitFor();
  assert.deepEqual(await page.evaluate(()=>[qa.live(),qa.captures.length,qa.speechTimes.length]),[0,2,1]);

  await begin([change]);
  await button('Antwort senden').waitFor();await button('Nein').click();
  await wait(()=>qa.live()===0 && qa.speechTimes.length===2);await page.waitForTimeout(650);
  assert.deepEqual(await page.evaluate(()=>[qa.captures.length,qa.commands.length,qa.deletes]),[2,1,0]);

  await begin([question,question]);
  await button('Antwort senden').waitFor();await page.waitForTimeout(150);await button('Antwort senden').click();
  await page.getByText('Kein Sprachauftrag erkannt.').waitFor();
  assert.equal(await page.evaluate(()=>qa.speechTimes.length),1);
  await page.waitForTimeout(650);assert.equal(await page.evaluate(()=>qa.captures.length),2,'same unresolved question reopened');
  await page.keyboard.press('Escape');

  const details = ['Welcher Tag?', 'Welche Uhrzeit?', 'Welche Person?', 'Welche Kategorie?']
    .map(question => ({name:'clarify',args:{question}}));
  await begin(details);
  for (let turn = 0; turn < 3; turn++) {
    await button('Antwort senden').waitFor();
    await page.waitForTimeout(150);
    await button('Antwort senden').click();
  }
  await page.locator('[data-voice-response] [data-voice-phase=ready]').waitFor();
  assert.deepEqual(await page.evaluate(()=>[qa.captures.length,qa.live(),qa.commands.length]),[4,0,4]);

  await begin([completed]);await wait(()=>qa.speechTimes.length===1);await page.waitForTimeout(750);
  assert.equal(await page.evaluate(()=>qa.captures.length),1,'normal statement reopened');

  await begin([question],{failTts:true});await page.getByText('Sprachausgabe nicht verfügbar.').waitFor();
  await page.waitForTimeout(700);assert.equal(await page.evaluate(()=>qa.captures.length),1);

  await begin([question],{delayReply:true});await wait(()=>qa.releaseMicrophone);
  await page.keyboard.press('Escape');await page.evaluate(()=>qa.releaseMicrophone());
  await wait(()=>qa.tracks.length===2 && !qa.live());assert.equal(await page.evaluate(()=>qa.commands.length),1);

  await begin([question]);await button('Antwort senden').waitFor();
  await page.evaluate(()=>{localStorage.setItem('dashbo_token','different-test-profile');window.dispatchEvent(new Event('dashbo:session-changed'));});
  await wait(()=>qa.live()===0);assert.equal(await page.evaluate(()=>qa.commands.length),1);

  await begin([question]);await wait(()=>qa.speechTimes.length===1);
  await page.evaluate(()=>{Object.defineProperty(document,'hidden',{value:true,configurable:true});document.dispatchEvent(new Event('visibilitychange'));});
  await page.waitForTimeout(800);
  assert.deepEqual(await page.evaluate(()=>[qa.captures.length,qa.commands.length]),[1,1]);

  if (speech) {
    await begin([question,completed],{autoSend:false});await button('Antwort senden').waitFor();await page.evaluate(()=>qa.speak());
    await page.waitForTimeout(3500);
    assert.deepEqual(await page.evaluate(()=>[qa.commands.length,qa.live()]),[1,1]);
    await button('Antwort senden').click();await wait(()=>qa.commands.length===2 && qa.speechTimes.length===2);

    await begin([question,completed]);await button('Antwort senden').waitFor();await page.evaluate(()=>qa.speak());
    await wait(()=>qa.commands.length===2 && qa.speechTimes.length===2);await page.waitForTimeout(650);
    assert.deepEqual(await page.evaluate(()=>[qa.captures.length,qa.live()]),[2,0]);
  }
  assert.deepEqual(errors,[]);
  console.log('Spoken follow-ups passed: post-playback drain, silence, touch, repeated question, completion, profile and visibility.' +
    (speech ? ' Synthetic spoken answer sent through Silero.' : ''));
} finally { await browser.close(); }

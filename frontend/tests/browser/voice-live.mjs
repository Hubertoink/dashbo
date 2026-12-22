import assert from 'node:assert/strict';
import { browser, openFixture } from './voice-fixture.mjs';

try {
  const {page, openMicrophone, completed, wait, button, errors} = await openFixture();
  await openMicrophone([completed], {live:true});
  await wait(() => window.qa.channel?.readyState === 'open');
  assert.equal(await page.evaluate(() => qa.liveVoice), 'nuri');
  await page.evaluate(() => {
    const send = event => qa.channel.send(JSON.stringify(event));
    for (const delta of ['Was steht ', 'morgen an?']) send({type:'session.input_transcript.delta',delta,start_ms:20});
    for (let i=0; i<2; i++) send({type:'session.delegation.created',offset_ms:60,delegation:{id:'one',target:'client'}});
  });
  await wait(() => qa.results.length > 0);
  const {commands,results,speechTimes} = await page.evaluate(() =>
    ({commands:qa.commands, results:qa.results, speechTimes:qa.speechTimes}));
  assert.equal(commands.length,1);
  assert.equal(commands[0].liveTranscript,'Was steht morgen an?');
  assert.equal(results[0].type,'session.commentary.append');
  assert.equal(results[0].delegation_id,'one');
  assert.match(results[0].content,/Kalender|Termin/);
  assert.deepEqual(speechTimes,[]);
  await button('Live-Gespräch beenden').click();
  await wait(() => qa.tracks.every(t => t.readyState === 'ended') && qa.channel.readyState === 'closed');
  assert.deepEqual(errors,[]);
  console.log('Live WebRTC loopback passed');
} finally {
  await browser.close();
}

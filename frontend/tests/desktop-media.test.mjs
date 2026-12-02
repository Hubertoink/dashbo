import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { mockConvertFileSrc } from '@tauri-apps/api/mocks';
import { createServer } from 'vite';

const server = await createServer({
  configFile: false, root: fileURLToPath(new URL('../', import.meta.url)),
  appType: 'custom', server: { middlewareMode: true, hmr: false, watch: null }
});
after(() => server.close());
const { mediaUrl } = await server.ssrLoadModule('/src/lib/desktop.ts');

test('background URLs use the web API or the authenticated protocol for the current desktop', () => {
  const filename = 'u4/Bild am See.png';
  assert.equal(mediaUrl(filename), '/api/media/u4/Bild am See.png');
  globalThis.window = {};
  globalThis.isTauri = true;
  globalThis.localStorage = {getItem: () => 'sample-session'};
  for (const [platform, expected] of [
    ['windows', 'http://dashbo-media.localhost'],
    ['linux', 'dashbo-media://localhost']
  ]) {
    mockConvertFileSrc(platform);
    assert.equal(mediaUrl(filename), expected + '/sample-session/u4%2FBild%20am%20See.png');
  }
});

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const { execFileSync, spawnSync } = require('node:child_process');
const { importWallpaper } = require('../src/services/wallpaperService');
const { ensureUserUploadDir, listImages, deleteImage } = require('../src/services/mediaService');

test('an MP4 produces one selectable wallpaper and deleting it removes both assets', async (t) => {
  if (spawnSync('ffmpeg', ['-version']).error?.code === 'ENOENT') {
    return t.skip('FFmpeg is required for MP4 import');
  }
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'dashbo-wallpaper-'));
  const previous = process.env.UPLOAD_DIR;
  t.after(async () => {
    if (previous === undefined) delete process.env.UPLOAD_DIR;
    else process.env.UPLOAD_DIR = previous;
    await fs.rm(root, { recursive: true, force: true });
  });
  process.env.UPLOAD_DIR = root;
  const destination = ensureUserUploadDir(1);
  const file = { destination, filename: 'sample.upload', path: path.join(destination, 'sample.upload') };
  execFileSync('ffmpeg', ['-nostdin', '-v', 'error', '-f', 'lavfi', '-i', 'testsrc2=size=96x54:rate=12',
    '-t', '1', '-c:v', 'mpeg4', '-f', 'mp4', file.path]);

  const name = await importWallpaper(file);
  assert.deepEqual(listImages({ userId: 1 }), ['u1/' + name]);
  const animation = await fs.readFile(path.join(destination, 'sample.live.webp'));
  assert.notEqual(animation.indexOf('ANMF'), animation.lastIndexOf('ANMF'));
  assert.ok(deleteImage({ userId: 1, filename: 'u1/' + name }).ok);
  assert.deepEqual(await fs.readdir(destination), []);

  await fs.writeFile(file.path, 'not a video');
  await assert.rejects(importWallpaper(file));
  assert.deepEqual(await fs.readdir(destination), []);
});

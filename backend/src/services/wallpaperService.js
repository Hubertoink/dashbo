const fs = require('node:fs/promises');
const path = require('node:path');
const { execFile } = require('node:child_process');
const { promisify } = require('node:util');
const args = require('./wallpaper-ffmpeg.json');

const run = promisify(execFile);

async function importWallpaper(file) {
  const stem = path.basename(file.filename, '.upload');
  const folder = file.destination;
  const staging = await fs.mkdtemp(path.join(folder, '.wallpaper-'));
  const poster = stem + '.live.jpg';
  const animation = path.join(folder, stem + '.live.webp');
  try {
    await fs.rename(file.path, path.join(staging, 'input.mp4'));
    await run('ffmpeg', args, { cwd: staging, timeout: 180000 });
    await fs.rename(path.join(staging, 'motion.webp'), animation);
    try {
      await fs.rename(path.join(staging, 'poster.jpg'), path.join(folder, poster));
    } catch (error) {
      await fs.rm(animation, { force: true });
      throw error;
    }
    return poster;
  } finally {
    await fs.rm(staging, { recursive: true, force: true });
  }
}

module.exports = { importWallpaper };

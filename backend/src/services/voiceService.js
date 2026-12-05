const { execFile } = require('node:child_process');
const { createCipheriv, createDecipheriv, randomBytes } = require('node:crypto');

function cipherKey() {
  const key = Buffer.from(process.env.VOICE_KEY_ENCRYPTION_KEY || '', 'base64');
  if (key.length !== 32) throw new Error('Die Schlüsselverwaltung für die Sprachsteuerung ist noch nicht eingerichtet.');
  return key;
}

function encryptKey(userId, key) {
  const nonce = randomBytes(12);
  const cipher = createCipheriv('aes-256-gcm', cipherKey(), nonce);
  cipher.setAAD(Buffer.from(String(userId)));
  const encrypted = Buffer.concat([cipher.update(key, 'utf8'), cipher.final()]);
  return Buffer.concat([nonce, cipher.getAuthTag(), encrypted]);
}

function decryptKey(userId, record) {
  const decipher = createDecipheriv('aes-256-gcm', cipherKey(), record.subarray(0, 12));
  decipher.setAAD(Buffer.from(String(userId)));
  decipher.setAuthTag(record.subarray(12, 28));
  return Buffer.concat([decipher.update(record.subarray(28)), decipher.final()]).toString('utf8');
}

const active = new Set();

async function callVoice(userId, action, key, body = {}) {
  if (active.has(userId) || active.size >= 8) throw new Error('Die Sprachsteuerung ist beschäftigt. Versuche es gleich noch einmal.');
  active.add(userId);
  try {
    let timeZone = 'Europe/Berlin';
    if (typeof body.timeZone === 'string') {
      timeZone = new Intl.DateTimeFormat('de', {timeZone: body.timeZone}).resolvedOptions().timeZone;
    }
    const result = await new Promise((resolve, reject) => {
      const child = execFile(process.env.DASHBO_VOICE_BIN || 'dashbo-voice', [], {
        timeout: 115000, maxBuffer: 24 * 1024 * 1024, windowsHide: true,
        env: {PATH: process.env.PATH, SystemRoot: process.env.SystemRoot, TZ: timeZone}
      }, (err, output) => {
        if (err) return reject(new Error('Der Sprachdienst ist gerade nicht erreichbar.'));
        try { resolve(JSON.parse(output)); }
        catch { reject(new Error('Der Sprachdienst hat eine unvollständige Antwort geliefert.')); }
      });
      child.stdin.on('error', () => {}); // execFile reports a failed or terminated worker.
      child.stdin.end(JSON.stringify({action, key, body}));
    });
    if (result.error) throw new Error(result.error);
    return result.value;
  } finally { active.delete(userId); }
}

module.exports = {encryptKey, decryptKey, callVoice};

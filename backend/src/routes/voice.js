const express = require('express');
const {requireAuth, attachUserContext} = require('../middleware/auth');
const {getPool} = require('../db');
const {callVoice, encryptKey, decryptKey} = require('../services/voiceService');

const voiceRouter = express.Router();
voiceRouter.use(requireAuth, attachUserContext);
voiceRouter.use('/command', express.json({limit: '5mb'}));
voiceRouter.use(express.json({limit: '32kb'}));
voiceRouter.use((_req, res, next) => { res.set('Cache-Control', 'no-store'); next(); });

async function config(userId) {
  const {rows} = await getPool().query('SELECT verification FROM voice_credentials WHERE user_id=$1', [userId]);
  return {configured: !!rows[0], verification: rows[0]?.verification ?? null};
}

function handle(route) {
  return async (req, res, next) => {
    try { await route(req, res, req.ctx.userId); }
    catch (error) { next(error); }
  };
}

voiceRouter.get('/config', handle(async (_req, res, userId) => res.json(await config(userId))));
voiceRouter.put('/config', handle(async (req, res, userId) => {
  const key = req.body?.key;
  if (typeof key !== 'string' || key.length > 512) return res.status(400).json({message: 'Ungültiger Schlüssel.'});
  if (!key.trim()) {
    await getPool().query('DELETE FROM voice_credentials WHERE user_id=$1', [userId]);
    return res.json({saved:true, configured:false, verification:null});
  }
  const encrypted = encryptKey(userId, key.trim());
  const verification = await callVoice(userId, 'check', key.trim());
  if (verification.status === 'invalid') return res.json({saved:false, attempt:verification});
  await getPool().query(`INSERT INTO voice_credentials(user_id, encrypted_key, verification) VALUES($1,$2,$3)
    ON CONFLICT(user_id) DO UPDATE SET encrypted_key=excluded.encrypted_key, verification=excluded.verification`,
    [userId, encrypted, verification]);
  res.json({saved:true, configured:true, verification});
}));

for (const action of ['check', 'command', 'speak', 'live']) {
  voiceRouter.post('/' + action, handle(async (req, res, userId) => {
    const {rows} = await getPool().query('SELECT encrypted_key, verification FROM voice_credentials WHERE user_id=$1', [userId]);
    if (!rows.length) return res.status(409).json({message:'Hinterlege zuerst deinen OpenAI-Schlüssel in den Einstellungen.'});
    const {encrypted_key: encrypted, verification: previous} = rows[0];
    const value = await callVoice(userId, action, decryptKey(userId, encrypted), req.body);
    if (action === 'check' || previous?.status !== 'verified') {
      const verification = action === 'check' ? value : {status:'verified', message:'Sprachverbindung bestätigt.', checkedAt:new Date().toISOString()};
      await getPool().query('UPDATE voice_credentials SET verification=$3 WHERE user_id=$1 AND encrypted_key=$2', [userId, encrypted, verification]);
    }
    res.json(action === 'check' ? await config(userId) : value);
  }));
}

voiceRouter.use((error, _req, res, _next) => {
  const parseFailure = error.type === 'entity.parse.failed' || error.type === 'entity.too.large';
  // Parser errors can contain the submitted credential or recording.
  res.status(parseFailure ? error.status : 503).json({message: parseFailure ? 'Ungültige oder zu große Anfrage.' :
    error.code ? 'Der Sprachdienst ist gerade nicht verfügbar.' : error.message});
});

module.exports = {voiceRouter};

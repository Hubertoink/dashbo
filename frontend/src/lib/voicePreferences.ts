const autoSendKey = 'dashbo_voice_auto_send';

export function readVoiceAutoSend(): boolean {
  try { return localStorage.getItem(autoSendKey) !== 'false'; }
  catch { return true; }
}

export function saveVoiceAutoSend(enabled: boolean) {
  localStorage.setItem(autoSendKey, String(enabled));
}

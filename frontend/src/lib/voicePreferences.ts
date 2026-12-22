export function readVoiceLive() {
  try { return localStorage.getItem('dashbo_voice_live') !== 'false'; }
  catch { return false; }
}

export function saveVoiceLive(enabled: boolean) {
  localStorage.setItem('dashbo_voice_live', String(enabled));
}

const autoSendKey = 'dashbo_voice_auto_send';

export function readVoiceAutoSend(): boolean {
  try { return localStorage.getItem(autoSendKey) !== 'false'; }
  catch { return true; }
}

export function saveVoiceAutoSend(enabled: boolean) {
  localStorage.setItem(autoSendKey, String(enabled));
}

export const wakeWordPreferenceEvent = 'dashbo:wake-word-preference';

function wakeWordKey(profileId: string): string {
  if (!profileId.trim()) throw new Error('Das aktive Profil fehlt.');
  return 'dashbo_voice_wake_word:' + profileId;
}

export function readWakeWordEnabled(profileId: string): boolean {
  try { return localStorage.getItem(wakeWordKey(profileId)) === 'true'; }
  catch { return false; }
}

export function saveWakeWordEnabled(profileId: string, enabled: boolean) {
  localStorage.setItem(wakeWordKey(profileId), String(enabled));
  window.dispatchEvent(new CustomEvent(wakeWordPreferenceEvent, {detail: {profileId, enabled}}));
}

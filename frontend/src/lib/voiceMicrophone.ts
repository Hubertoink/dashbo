const preferenceKey = 'dashbo_voice_microphone';

export function readVoiceMicrophone(): string {
  try { return localStorage.getItem(preferenceKey) ?? ''; }
  catch { return ''; }
}

export function saveVoiceMicrophone(deviceId: string) {
  localStorage.setItem(preferenceKey, deviceId);
}

export async function openVoiceMicrophone(deviceId = readVoiceMicrophone(), constraints: MediaTrackConstraints = {}) {
  if (!navigator.mediaDevices?.getUserMedia) throw new Error('Diese App kann nicht auf das Mikrofon zugreifen.');
  try {
    return await navigator.mediaDevices.getUserMedia({audio: {
      echoCancellation: true, noiseSuppression: true, ...constraints,
      ...(deviceId ? {deviceId: {exact: deviceId}} : {})
    }});
  } catch (e) {
    const messages: Record<string, string> = {
      NotAllowedError: 'Der Mikrofonzugriff wurde nicht erlaubt.',
      NotFoundError: 'Es wurde kein Mikrofon gefunden.',
      OverconstrainedError: 'Das gewählte Mikrofon ist nicht verfügbar. Wähle in der Sprachsteuerung ein anderes Mikrofon.',
      NotReadableError: 'Das Mikrofon konnte nicht geöffnet werden. Prüfe das Eingabegerät in den Sound-Einstellungen.'
    };
    if (e instanceof Error && messages[e.name]) throw new Error(messages[e.name]);
    throw e;
  }
}

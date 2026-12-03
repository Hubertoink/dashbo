"""Use the built dashboard and WebKitGTK's real getUserMedia on a private PulseAudio source."""
import base64
import io
import json
import mimetypes
from pathlib import Path
import struct
import subprocess
import sys
import wave
from urllib.parse import unquote, urlsplit

import gi
gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import Gio, GLib, Gtk, WebKit2


# Replace the native service boundary and the available recorder codecs. The
# permission request, MediaStream, AudioWorklet, resampler and WAV stay real.
FIXTURE = r"""
(() => {
  const report = (type, data) => webkit.messageHandlers.test.postMessage(JSON.stringify({type, data}));
  const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
  localStorage.setItem('dashbo_token', 'virtual-audio-test');
  localStorage.setItem('dashbo_voice_auto_send', 'false');
  localStorage.setItem('dashbo_muso_enabled', '0');
  const original = window.MediaRecorder;
  if (MODE === 'missing') Object.defineProperty(window, 'MediaRecorder', {value:undefined});
  if (MODE === 'no-mime') Object.defineProperty(original, 'isTypeSupported', {value:()=>false});
  const tracks = [];
  const capture = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
  navigator.mediaDevices.getUserMedia = async constraints => {
    // Voice processing can suppress the fixture's continuous sine wave as noise.
    const stream = await capture({...constraints, audio:{...constraints.audio,
      echoCancellation:false, noiseSuppression:false, autoGainControl:false}});
    tracks.push(...stream.getAudioTracks());
    return stream;
  };
  window.isTauri = true;
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {unregisterListener() {}};
  window.__TAURI_INTERNALS__ = {
    metadata:{currentWindow:{label:'main'}},
    transformCallback:()=>0,
    invoke:async (_cmd, {path, body} = {}) => {
      if (!path) return {};
      if (path === '/auth/me') return {id:1,isAdmin:true,calendarId:1,role:'admin',name:'Test',email:'qa@example.invalid'};
      if (path === '/desktop/voice/config') return {configured:true};
      if (path === '/desktop/voice/command') {
        report('wav', {format:body.format, data:body.audio, origin:location.href, secure:isSecureContext,
          platform:navigator.platform, tracks:tracks.map(track => track.readyState)});
        return {transcript:'Test', action:{name:'read_calendar_day',args:{date:'2027-01-21'}}};
      }
      if (path === '/settings') return {images:[],backgroundRotateImages:[],todoEnabled:false,newsEnabled:false,holidaysEnabled:false};
      if (path.includes('/todos')) return {items:[],listNames:[]};
      if (path.includes('scribble')) return {scribbles:[]};
      if (/events|holidays|persons|tags|calendars/.test(path)) return [];
      return {};
    }
  };
  async function waitFor(selector) {
    for (let i=0; i<200; i++) {
      const element = document.querySelector(selector);
      if (element) return element;
      await sleep(100);
    }
    throw Error('Missing '+selector+'; '+document.body.innerText.slice(-600));
  }
  function activate(element) {
    element.focus();
    if (document.activeElement !== element) throw Error('Cannot focus '+element.getAttribute('aria-label'));
    report('press-enter', null);
  }
  window.addEventListener('load', async () => {
    try {
      activate(await waitFor('[aria-label="Agenda-Aktionen einblenden"]'));
      activate(await waitFor('#day-agenda-actions[data-expanded=true] [aria-label="Sprachsteuerung starten"]'));
      const stop = await waitFor('[data-voice-phase=listening]');
      await sleep(3500);
      activate(stop);
    } catch (error) { report('error', String(error)); }
  });
})();
"""


def register_assets(context, root):
    def serve(request):
        parsed = urlsplit(request.get_uri())
        path = (root / unquote(parsed.path).lstrip("/")).resolve()
        if path == root:
            path = root / "index.html"
        if parsed.hostname != "localhost" or not path.is_relative_to(root) or not path.is_file():
            response = WebKit2.URISchemeResponse.new(Gio.MemoryInputStream.new(), 0)
            response.set_status(404, "Not found")
            request.finish_with_response(response)
            return
        data = path.read_bytes()
        stream = Gio.MemoryInputStream.new_from_bytes(GLib.Bytes.new(data))
        request.finish(stream, len(data), mimetypes.guess_type(str(path))[0] or "application/octet-stream")

    context.get_security_manager().register_uri_scheme_as_secure("tauri")
    context.register_uri_scheme("tauri", serve)


def capture(root, mode):
    context = WebKit2.WebContext.new_ephemeral()
    register_assets(context, root)
    manager = WebKit2.UserContentManager()
    manager.register_script_message_handler("test")
    manager.add_script(WebKit2.UserScript.new(FIXTURE.replace("MODE", json.dumps(mode)),
                       WebKit2.UserContentInjectedFrames.TOP_FRAME, WebKit2.UserScriptInjectionTime.START, None, None))
    view = WebKit2.WebView(web_context=context, user_content_manager=manager)
    view.get_settings().set_property("enable-media-stream", True)
    window = Gtk.Window(title="Dashbo virtual WAV test")
    window.set_default_size(1200, 768)
    window.add(view)
    messages = []
    permissions = []

    def permit(_view, request):
        if (isinstance(request, WebKit2.UserMediaPermissionRequest)
                and request.get_property("is-for-audio-device") and not request.get_property("is-for-video-device")):
            permissions.append(True)
            request.allow()
        else:
            request.deny()
        return True

    def receive(_manager, result):
        message = json.loads(result.get_js_value().to_string())
        if message["type"] == "press-enter":
            subprocess.run(["xdotool", "key", "--clearmodifiers", "Return"], check=True)
        else:
            messages.append(message)
            Gtk.main_quit()

    view.connect("permission-request", permit)
    manager.connect("script-message-received::test", receive)
    window.show_all()
    view.grab_focus()
    view.load_uri("tauri://localhost/")
    GLib.timeout_add_seconds(48, Gtk.main_quit)
    Gtk.main()
    window.destroy()
    assert messages and messages[0]["type"] == "wav", messages
    result = messages[0]["data"]
    assert result["origin"] == "tauri://localhost/" and result["secure"]
    assert permissions and result["tracks"] == ["ended"], "Microphone permission or track release failed"
    assert result["format"] == "wav" and result["platform"].lower().startswith("linux")
    return base64.b64decode(result["data"], validate=True)


def verify_audio(data):
    with wave.open(io.BytesIO(data)) as audio:
        assert (audio.getframerate(), audio.getsampwidth(), audio.getnchannels()) == (16000, 2, 1)
        samples = [v for v, in struct.iter_unpack("<h", audio.readframes(audio.getnframes()))]
    # Capture startup and virtualized audio scheduling can add silence. Verify
    # the period of positive zero crossings in active, disjoint 50 ms windows.
    matching = []
    for offset in range(0, len(samples) - 799, 800):
        window = samples[offset:offset+800]
        crossings = [i for i in range(1, len(window)) if window[i-1] <= 0 < window[i]]
        if len(crossings) < 15 or max(map(abs, window)) < 100:
            continue
        periods = [b - a for a, b in zip(crossings, crossings[1:])]
        if sum(35 <= period <= 38 for period in periods) >= len(periods) * 0.9:
            matching.append(16000 / (sum(periods) / len(periods)))
    if len(matching) >= 3:
        return len(samples), round(sum(matching) / len(matching))
    raise AssertionError(f"Virtual 440 Hz input missing from {len(samples)} samples (peak {max(map(abs, samples), default=0)})")


if __name__ == "__main__":
    if subprocess.check_output(["pactl", "get-default-source"], text=True).strip() != "dashbo_fixture":
        sys.exit("Run test_ubuntu_voice_wav.sh to create the isolated virtual microphone")
    mode = sys.argv[2]
    samples, frequency = verify_audio(capture(Path(sys.argv[1]).resolve(strict=True), mode))
    version = f"{WebKit2.get_major_version()}.{WebKit2.get_minor_version()}.{WebKit2.get_micro_version()}"
    print(f"PASS WebKitGTK {version} ({mode}): {samples} mono PCM16 samples at 16000 Hz, virtual input {frequency} Hz")

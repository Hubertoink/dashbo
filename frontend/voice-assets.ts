import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import type {Plugin} from 'vite';

/** Ship the CPU runtime and a single Silero model into the same origin as the app. */
export function voiceAssets(): Plugin {
  const files = [
    ['@ricky0123/vad-web', 'silero_vad_v5.onnx', 'application/octet-stream'],
    ['@ricky0123/vad-web', 'vad.worklet.bundle.min.js', 'text/javascript'],
    ['onnxruntime-web', 'ort-wasm-simd-threaded.mjs', 'text/javascript'],
    ['onnxruntime-web', 'ort-wasm-simd-threaded.wasm', 'application/wasm']
  ];
  const assets = files.map(([pkg, name, mime]) => ({
    path: 'voice-vad/' + name, mime, source: fileURLToPath(new URL('./node_modules/' + pkg + '/dist/' + name, import.meta.url))
  }));
  let embed = false;
  return {
    name: 'local-voice-assets',
    configResolved(config) { embed = config.mode === 'desktop' && !config.build.ssr; },
    configureServer(server) {
      server.middlewares.use((request, response, next) => {
        const path = request.url?.split('?')[0];
        const asset = assets.find(asset => '/' + asset.path === path);
        if (!asset) return next();
        response.setHeader('Content-Type', asset.mime);
        response.end(readFileSync(asset.source));
      });
    },
    generateBundle() {
      if (embed) for (const asset of assets) this.emitFile({ type:'asset', fileName:asset.path, source:readFileSync(asset.source) });
    }
  };
}

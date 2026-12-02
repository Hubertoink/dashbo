import {execFileSync} from 'node:child_process';
import {existsSync, readFileSync, renameSync, writeFileSync} from 'node:fs';
import {homedir} from 'node:os';
import {join, resolve} from 'node:path';
import {createRequire} from 'node:module';

const require = createRequire(import.meta.url);
const config = require('../src-tauri/tauri.conf.json');
const version = config.version;
if (process.argv.length !== 3) throw Error('Aufruf: npm run desktop:prepare-update -- <Verzeichnis der Release-Pakete>');
const directory = resolve(process.argv[2]);
const key = process.env.TAURI_SIGNING_PRIVATE_KEY_PATH || join(homedir(), '.tauri', 'dashbohub-updater.key');
const cli = require.resolve('@tauri-apps/cli/tauri.js');
const env = {...process.env, TAURI_SIGNING_PRIVATE_KEY_PASSWORD:process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? ''};
if (!env.TAURI_SIGNING_PRIVATE_KEY) {
  if (!existsSync(key)) throw Error('Der private Dashbohub-Signaturschlüssel fehlt.');
  if (existsSync(key + '.pub') && readFileSync(key + '.pub','utf8').trim() !== config.plugins.updater.pubkey) {
    throw Error('Der öffentliche Schlüssel passt nicht zur Dashbohub-Konfiguration.');
  }
  env.TAURI_SIGNING_PRIVATE_KEY_PATH = key;
}

const platforms = {};
for (const [platform, suffix] of Object.entries({
  'windows-x86_64-nsis':'x64-setup.exe',
  'linux-x86_64-deb':'amd64.deb',
  'linux-x86_64-appimage':'amd64.AppImage'
})) {
  const name = `Dashbohub_${version}_${suffix}`;
  const file = join(directory, name);
  if (!existsSync(file)) continue;
  execFileSync(process.execPath, [cli,'signer','sign','--app-version',version,file], {env, stdio:['ignore','ignore','inherit']});
  platforms[platform] = {signature:readFileSync(file + '.sig','utf8').trim(),
    url:`https://github.com/Hubertoink/dashbo/releases/download/v${version}/${name}`};
}
if (!Object.keys(platforms).length) throw Error(`Keine Pakete für Dashbohub ${version} gefunden.`);
const manifest = join(directory, 'latest.json');
writeFileSync(manifest + '.tmp', JSON.stringify({version, platforms}, null, 2) + '\n');
renameSync(manifest + '.tmp', manifest);
console.log(`Updateinformationen für ${Object.keys(platforms).join(', ')}: ${manifest}`);

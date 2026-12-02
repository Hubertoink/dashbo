import { execFileSync } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const expected = JSON.parse(readFileSync(join(root, 'src-tauri/windows/muso.json'), 'utf8'));
const arch = process.env.TAURI_ENV_ARCH || process.arch;
if (!['x64', 'x86_64'].includes(arch)) throw Error('Das kombinierte Windows-Paket benötigt ein x64-Ziel.');
if (!/^\d+\.\d+\.\d+$/.test(expected.version)) throw Error('Ungültige Muso-Version im Bundle-Manifest.');

function findInstaller() {
  if (process.env.MUSO_INSTALLER) return resolve(process.env.MUSO_INSTALLER);
  const repos = [resolve(root, '../Muso'), resolve(root, '../../Muso')];
  for (const repo of repos) {
    const configPath = join(repo, 'src-tauri/tauri.conf.json');
    if (!existsSync(configPath)) continue;
    const config = JSON.parse(readFileSync(configPath, 'utf8'));
    if (['identifier', 'productName', 'version'].some(key => config[key] !== expected[key])) continue;
    const installer = join(repo, 'src-tauri/target/release/bundle/nsis', `Muso_${expected.version}_x64-setup.exe`);
    if (existsSync(installer)) return installer;
  }
  throw Error(`Muso ${expected.version} im Nachbar-Repo bauen oder MUSO_INSTALLER auf dessen x64-Setup setzen.`);
}

const source = findInstaller();
const payload = join(root, 'src-tauri/target/muso-bundle/Muso-setup.exe');
const temporary = join(dirname(payload), randomUUID() + '.exe');
mkdirSync(dirname(payload), { recursive: true });
try {
  copyFileSync(source, temporary);
  // Both the application and its installer carry the same product version.
  // Verify the NSIS header as well, so passing muso.exe cannot start a player during setup.
  const bytes = readFileSync(temporary);
  const nsisSignature = Buffer.concat([Buffer.from([0xef, 0xbe, 0xad, 0xde]), Buffer.from('NullsoftInst', 'ascii')]);
  if (!bytes.subarray(0, 2).equals(Buffer.from('MZ')) || !bytes.includes(nsisSignature)) {
    throw Error('MUSO_INSTALLER muss auf den gebauten NSIS-Installer zeigen.');
  }
  const metadata = JSON.parse(execFileSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command',
    '[Diagnostics.FileVersionInfo]::GetVersionInfo($env:MUSO_BUNDLE_INPUT) | Select-Object ProductName,ProductVersion | ConvertTo-Json -Compress'],
    { env: { ...process.env, MUSO_BUNDLE_INPUT: temporary }, encoding: 'utf8', windowsHide: true }));
  if (metadata.ProductName !== expected.productName || metadata.ProductVersion !== expected.version) {
    throw Error(`Erwartet: Muso ${expected.version}. Gefunden: ${metadata.ProductName} ${metadata.ProductVersion}.`);
  }
  renameSync(temporary, payload);
  writeFileSync(join(dirname(payload), 'version.nsh'), `!define DASHBO_MUSO_VERSION "${expected.version}"\n`);
  console.log(`Muso ${expected.version}: ${source} (SHA-256 ${createHash('sha256').update(bytes).digest('hex')})`);
} finally {
  rmSync(temporary, { force: true });
}

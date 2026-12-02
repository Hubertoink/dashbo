import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, delimiter } from 'node:path';
import { createRequire } from 'node:module';
import { spawn, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const require = createRequire(import.meta.url);
const cargoBin = join(process.env.CARGO_HOME || join(homedir(), '.cargo'), 'bin');
const cargoExe = process.platform === 'win32' ? 'cargo.exe' : 'cargo';
if (existsSync(join(cargoBin, cargoExe))) process.env.PATH += delimiter + cargoBin;
const args = process.argv.slice(2);
if (process.platform === 'linux' && args[0] === 'build') {
  const prepare = fileURLToPath(new URL('./prepare-muso-linux.sh', import.meta.url));
  const result = spawnSync('bash', [prepare], {stdio:'inherit'});
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
  args.push('--config', fileURLToPath(new URL('../src-tauri/linux/muso-bundle.json', import.meta.url)));
}
const child = spawn(process.execPath, [require.resolve('@tauri-apps/cli/tauri.js'), ...args], {stdio:'inherit'});
child.on('error', error => { console.error(error.message); process.exitCode = 1; });
child.on('exit', code => { process.exitCode = code ?? 1; });

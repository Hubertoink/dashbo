// Compile the actual installer hook against a disposable NSIS dependency installer.
// All registry entries and files belong to this test. No production setup is executed.
import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const nsis = process.env.MAKENSIS || join(process.env.LOCALAPPDATA, 'tauri/NSIS-3.13/makensis.exe');
const folder = mkdtempSync(join(tmpdir(), 'dashbo-nsis-'));
const key = 'Software\\DashboMusoBundleTest-' + randomUUID();
const payload = join(folder, 'muso-fixture.exe');
const installer = join(folder, 'dashbo-fixture.exe');
const app = join(folder, 'custom-install/muso.exe');
const count = join(folder, 'runs.txt');
const result = join(folder, 'dashboard-installed');
const failure = join(folder, 'fail');
const incomplete = join(folder, 'incomplete');
const running = join(folder, 'running');

function compile(name, lines) {
  const file = join(folder, name + '.nsi');
  writeFileSync(file, lines.join('\r\n'), 'utf8');
  execFileSync(nsis, ['-INPUTCHARSET','UTF8','-V2',file], { windowsHide: true });
}
function fixture(name, version) {
  const exe = join(folder, name + '.exe');
  compile(name, [
    'Unicode true', 'RequestExecutionLevel user', 'SilentInstall silent',
    'Name "Muso fixture"', `OutFile "${exe}"`, `VIProductVersion "${version}.0"`,
    'VIAddVersionKey "ProductName" "Muso"', `VIAddVersionKey "FileVersion" "${version}"`,
    'VIAddVersionKey "FileDescription" "Muso fixture"', 'VIAddVersionKey "LegalCopyright" "Test fixture"',
    'Section', 'SetRegView 64',
    'StrCmp "$EXEFILE" "muso.exe" 0 setup', `FileOpen $0 "${running}" w`, 'FileClose $0', 'Sleep 20000', 'Quit',
    'setup:', `FileOpen $0 "${count}" a`, 'FileSeek $0 0 END', 'FileWrite $0 "x"', 'FileClose $0',
    `IfFileExists "${failure}" 0 install`, 'SetErrorLevel 23', 'Quit',
    'install:', `IfFileExists "${incomplete}" 0 +2`, 'Quit', `CreateDirectory "${join(folder,'custom-install')}"`,
    `System::Call 'kernel32::CopyFileW(w "$EXEPATH", w "${app}", i 0) i .r0'`,
    `WriteRegStr HKCU "${key}" "" "${join(folder,'custom-install')}"`, 'SectionEnd',
  ]);
  return exe;
}
function run(expectSuccess, expectedRuns) {
  rmSync(result, { force: true });
  const r = spawnSync(installer, ['/S'], { windowsHide: true, timeout: 20000 });
  if (r.error) throw r.error;
  assert.equal(r.status === 0, expectSuccess, 'installer exit ' + r.status);
  assert.equal(existsSync(result), expectSuccess, 'main app copy reached');
  assert.equal(readFileSync(count, 'utf8').length, expectedRuns, 'dependency invocations');
}
try {
  const expected = JSON.parse(readFileSync(join(root, 'src-tauri/windows/muso.json'), 'utf8')).version;
  const current = fixture('muso-fixture', expected);
  const old = fixture('old', '0.1.0');
  const newer = fixture('newer', '9.0.0');
  compile('dashbo-fixture', [
    'Unicode true', 'RequestExecutionLevel user', 'SilentInstall silent',
    'Name "Dashbo fixture"', `OutFile "${installer}"`,
    `!define TAURIDIR "${join(root,'src-tauri')}"`, `!define DASHBO_MUSO_REGKEY "${key}"`,
    `!define DASHBO_MUSO_PAYLOAD "${payload}"`, `!define DASHBO_MUSO_VERSION "${expected}"`,
    `!include "${join(root,'src-tauri/windows/install-muso.nsh')}"`,
    'Section', 'SetRegView 64', '!insertmacro NSIS_HOOK_PREINSTALL',
    `FileOpen $0 "${result}" w`, 'FileClose $0', 'SectionEnd',
  ]);
  run(true, 1); // new installation
  run(true, 1); // identical release, custom directory
  copyFileSync(newer, app);
  run(true, 1); // preserve a newer Muso
  copyFileSync(old, app);
  const player = spawn(app, ['/S'], { windowsHide: true, stdio: 'ignore' });
  const stopped = once(player, 'exit');
  try {
    for (let n = 0; n < 100 && !existsSync(running); n++) await new Promise(resolve => setTimeout(resolve, 50));
    assert.ok(existsSync(running), 'old player started');
    run(false, 1); // active old player is left running
    assert.equal(player.exitCode, null);
  } finally { player.kill(); await stopped; }
  writeFileSync(failure, '');
  run(false, 2); // a failed child cannot report successful Dashbo installation
  rmSync(failure);
  writeFileSync(incomplete, '');
  run(false, 3); // child returned success without finishing installation
  rmSync(incomplete);
  run(true, 4); // retry, upgrade the old version
  assert.deepEqual(readFileSync(current), readFileSync(app));
  rmSync(app);
  run(true, 5); // repair stale registration
  console.log('NSIS hook passed fresh install, equal/newer versions, running player, failed/incomplete upgrade, retry and repair.');
} finally {
  spawnSync('reg.exe', ['delete','HKCU\\' + key,'/f','/reg:64'], { windowsHide:true });
  if (dirname(resolve(folder)) === resolve(tmpdir()) && basename(folder).startsWith('dashbo-nsis-')) {
    rmSync(folder, { recursive:true, force:true });
  }
}

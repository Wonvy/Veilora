// Builds the installer for one kind of computer: this one, or the Rust target named on the command line.
import { execFileSync } from 'node:child_process'
import { copyFileSync, globSync, mkdirSync, readFileSync } from 'node:fs'

const { version } = JSON.parse(readFileSync('package.json', 'utf8'))
const triple = process.argv[2] ?? /host: (\S+)/.exec(execFileSync('rustc', ['-vV'], { encoding: 'utf8' }))[1]
const windows = triple.includes('windows'), end = windows ? '.exe' : ''
const name = windows ? 'windows' : triple.startsWith('aarch64') ? 'mac-arm64' : 'mac-x64'
const run = (cmd, ...args) => execFileSync(cmd, args, { stdio: 'inherit' })
const release = `target/${triple}/release`, out = 'build/installers'

run('cargo', 'build', '--release', '--locked', '-p', 'veilora-server', '--target', triple)
// The bundler wants the name of the target in the file name and takes it off again.
mkdirSync('build/server', { recursive: true })
copyFileSync(`${release}/veilora-server${end}`, `build/server/veilora-server-${triple}${end}`)
run(process.execPath, 'node_modules/@tauri-apps/cli/tauri.js', 'build', '--target', triple, '--bundles', windows ? 'nsis' : 'dmg', '--config', JSON.stringify({ bundle: { externalBin: ['../build/server/veilora-server'] } }))

mkdirSync(out, { recursive: true })
const [made] = globSync(`${release}/bundle/${windows ? 'nsis' : 'dmg'}/Veilora_${version}_*${windows ? '-setup.exe' : '.dmg'}`)
copyFileSync(made, `${out}/Veilora-${version}-${name}${windows ? '-setup.exe' : '.dmg'}`)
// For online updates; scripts/package-update.mjs signs it.
copyFileSync(`${release}/veilora-server${end}`, `${out}/veilora-${version}-${name}.server`)

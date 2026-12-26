// Uploads the files in build/installers to R2 and then points latest.json at them.
// Uses this computer's own Cloudflare sign-in (npx wrangler login, or the CLOUDFLARE_* variables); no keys are stored in the project.
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, statSync, writeFileSync } from 'node:fs'

const { version, updates, r2 } = JSON.parse(readFileSync('package.json', 'utf8'))
if (!r2 || !updates) throw new Error('Set "r2" (bucket/folder) and "updates" (its public address) in package.json first.')
const dir = 'build/installers', base = updates.replace(/\/+$/, ''), adding = process.argv.includes('--add-installers')
const local = (f) => existsSync(`${dir}/${f}`)
// The query keeps "not there yet" answers out of Cloudflare's cache.
const online = async (f) => (await fetch(`${base}/${f}?check=${Date.now()}`, { method: 'HEAD' })).ok

const file = `veilora-${version}.update`
if (!local(file)) throw new Error(`Missing ${file}: run "npm run dist:update" first.`)
// Installed copies and caches keep a version's files for good, so a published version is never replaced.
if (!adding && (await online(file))) throw new Error(`${version} is already published: raise "version" in package.json, or pass --add-installers to add missing installers.`)

const names = { windows: `Veilora-${version}-windows-setup.exe`, 'mac-arm64': `Veilora-${version}-mac-arm64.dmg`, 'mac-x64': `Veilora-${version}-mac-x64.dmg` }
const installers = {}, upload = []
for (const f of [file]) if (!(await online(f))) upload.push(f)
for (const [k, f] of Object.entries(names)) {
  const there = await online(f)
  if (there || local(f)) installers[k] = f
  if (!there && local(f)) upload.push(f)
}
const put = (f, cache) => {
  console.log(`-> ${f}`)
  execFileSync('npx', ['--yes', 'wrangler', 'r2', 'object', 'put', `${r2}/${f}`, '--file', `${dir}/${f}`, '--remote', '--cache-control', `"${cache}"`], { stdio: ['ignore', 'ignore', 'inherit'], shell: true })
}
for (const f of upload) put(f, 'public, max-age=31536000, immutable')
// latest.json goes last, so nobody is offered an update that is still uploading.
const size = Number((await fetch(`${base}/${file}?check=${Date.now()}`, { method: 'HEAD' })).headers.get('content-length')) || statSync(`${dir}/${file}`).size
writeFileSync(`${dir}/latest.json`, JSON.stringify({ version, notes: existsSync('RELEASE_NOTES.md') ? readFileSync('RELEASE_NOTES.md', 'utf8').trim() : '', file, size, installers }, null, 2))
put('latest.json', 'no-cache')
const live = await fetch(`${base}/latest.json`, { cache: 'no-store' }).then((r) => r.json())
console.log(live.version === version ? `Published ${version} at ${base}` : `Uploaded, but ${base} still shows ${live.version}`)

// Uploads the files in build/installers to R2 and then points latest.json at them.
// Uses this computer's own Cloudflare sign-in (npx wrangler login, or the CLOUDFLARE_* variables); no keys are stored in the project.
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'

const { version, updates: address, r2 } = JSON.parse(readFileSync('package.json', 'utf8'))
if (!r2 || !address) throw new Error('Set "r2" (bucket/folder) and "updates" (its public address) in package.json first.')
const dir = 'build/installers', base = address.replace(/\/+$/, ''), adding = process.argv.includes('--add-files')
const local = (f) => existsSync(`${dir}/${f}`)
// The query keeps "not there yet" answers out of Cloudflare's cache.
const head = (f) => fetch(`${base}/${f}?check=${Date.now()}`, { method: 'HEAD' })
const files = { windows: 'windows-setup.exe', 'mac-arm64': 'mac-arm64.dmg', 'mac-x64': 'mac-x64.dmg' }

const upload = [], online = [], installers = {}, updates = {}
for (const [target, end] of Object.entries(files)) {
  for (const [list, f] of [[installers, `Veilora-${version}-${end}`], [updates, `veilora-${version}-${target}.update`]]) {
    const there = (await head(f)).ok
    if (there) online.push(f)
    else if (local(f)) upload.push(f)
    if (there || local(f)) list[target] = f
  }
}
// Installed copies and caches keep a version's files for good, so a published version is never replaced.
if (online.length && !adding) throw new Error(`${version} is already published: raise "version" in package.json, or pass --add-files to add missing files.`)
if (!Object.keys(updates).length) throw new Error('No signed updates: run "npm run dist:update" first.')
const put = (f, cache) => {
  console.log(`-> ${f}`)
  execFileSync('npx', ['--yes', 'wrangler', 'r2', 'object', 'put', `${r2}/${f}`, '--file', `${dir}/${f}`, '--remote', '--cache-control', `"${cache}"`], { stdio: ['ignore', 'ignore', 'inherit'], shell: true })
}
for (const f of upload) put(f, 'public, max-age=31536000, immutable')
for (const [target, file] of Object.entries(updates)) {
  const r = await head(file)
  if (!r.ok) throw new Error(`${file} did not arrive`)
  updates[target] = { file, size: Number(r.headers.get('content-length')) }
}
// latest.json goes last, so nobody is offered an update that is still uploading.
const notes = existsSync('RELEASE_NOTES.md') ? readFileSync('RELEASE_NOTES.md', 'utf8').trim() : ''
writeFileSync(`${dir}/latest.json`, JSON.stringify({ version, notes, updates, installers }, null, 2))
put('latest.json', 'no-cache')
const live = await fetch(`${base}/latest.json`, { cache: 'no-store' }).then((r) => r.json())
console.log(live.version === version ? `Published ${version} at ${base}` : `Uploaded, but ${base} still shows ${live.version}`)

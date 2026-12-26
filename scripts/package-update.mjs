// Signs the servers in build/installers for online updates. The private key never leaves this computer.
import { createPrivateKey, createPublicKey, sign } from 'node:crypto'
import { globSync, readFileSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { gzipSync } from 'node:zlib'

const { version } = JSON.parse(readFileSync('package.json', 'utf8'))
const shell = Number(/SHELL: u64 = (\d+)/.exec(readFileSync('desktop/src/updates.rs', 'utf8'))[1])
const secret = createPrivateKey(readFileSync(process.env.VEILORA_SIGNING_KEY || join(homedir(), '.veilora', 'update-key.pem')))
const ours = createPublicKey(secret).export({ type: 'spki', format: 'pem' })
if (ours.trim() !== readFileSync('desktop/update-key.pub', 'utf8').trim()) throw new Error('This key does not match desktop/update-key.pub: installed copies would refuse the update.')
const files = globSync(`build/installers/veilora-${version}-*.server`)
if (!files.length) throw new Error(`Nothing to sign for ${version}: run "npm run dist" first, or put the .server files from GitHub into build/installers.`)
for (const f of files) {
  const target = f.slice(f.indexOf(version) + version.length + 1, -'.server'.length)
  const body = Buffer.concat([Buffer.from(`${JSON.stringify({ version, shell, target })}\n`), gzipSync(readFileSync(f), { level: 9 })])
  const file = f.replace(/server$/, 'update')
  writeFileSync(file, Buffer.concat([sign(null, body, secret), body]))
  console.log(`${file} ${(body.length / 1e6).toFixed(1)} MB`)
}

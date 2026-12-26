// Packs build/bundle into one signed file for online updates. The private key never leaves this computer.
import { createPrivateKey, createPublicKey, sign } from 'node:crypto'
import { globSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { gzipSync } from 'node:zlib'
import { PUBLIC_KEY } from '../desktop/key.mjs'

const from = 'build/bundle', key = process.env.VEILORA_SIGNING_KEY || join(homedir(), '.veilora', 'update-key.pem')
const { version, shell } = JSON.parse(readFileSync(`${from}/package.json`, 'utf8'))
const files = {}
for (const f of globSync('**/*', { cwd: from })) if (statSync(join(from, f)).isFile()) files[f.replaceAll('\\', '/')] = readFileSync(join(from, f)).toString('base64')
const body = gzipSync(JSON.stringify({ version, shell, files }), { level: 9 })
const secret = createPrivateKey(readFileSync(key))
if (!process.env.VEILORA_SIGNING_KEY && createPublicKey(secret).export({ type: 'spki', format: 'pem' }).trim() !== PUBLIC_KEY.trim()) throw new Error('This key does not match desktop/key.mjs: installed copies would refuse the update.')
mkdirSync('build/installers', { recursive: true })
const file = `build/installers/veilora-${version}.update`
writeFileSync(file, Buffer.concat([sign(null, body, secret), body]))
console.log(`${file} ${(body.length / 1e6).toFixed(1)} MB`)

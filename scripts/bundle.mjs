// Turns the server and the built web pages into one folder that runs without node_modules.
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { build } from 'esbuild'
import { SHELL } from '../desktop/updates.mjs'

const pkg = JSON.parse(readFileSync('package.json', 'utf8'))
const version = process.env.VEILORA_VERSION || pkg.version
const out = 'build/bundle'
rmSync(out, { recursive: true, force: true })
mkdirSync(out, { recursive: true })
await build({
  entryPoints: ['server/src/main.ts'], outfile: `${out}/server.mjs`, bundle: true, platform: 'node', target: 'node24', format: 'esm', minifySyntax: true, legalComments: 'inline', logLevel: 'warning',
  define: { __VERSION__: JSON.stringify(version), __UPDATES__: JSON.stringify(pkg.updates ?? '') },
  banner: { js: "import { createRequire as __cr } from 'node:module'; import { fileURLToPath as __fp } from 'node:url'; const require = __cr(import.meta.url), __filename = __fp(import.meta.url), __dirname = import.meta.dirname;" },
})
cpSync('web/dist', `${out}/web`, { recursive: true })
writeFileSync(`${out}/package.json`, JSON.stringify({ name: 'veilora', version, shell: SHELL, type: 'module' }))
console.log(`bundle ${version}`)

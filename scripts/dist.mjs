// Builds the installer for the system this runs on. The version comes from package.json in the project root.
import { readFileSync } from 'node:fs'
import { build } from 'electron-builder'

const { version } = JSON.parse(readFileSync('package.json', 'utf8'))
await build({ config: { extends: 'desktop/builder.yml', extraMetadata: { version } }, publish: 'never', [process.platform === 'darwin' ? 'mac' : 'win']: [] })

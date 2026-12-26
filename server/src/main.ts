import { join, resolve } from 'node:path'
import { buildApp, lanAddresses } from './app.ts'
import { shell } from './updates.ts'

declare const __VERSION__: string | undefined

const root = resolve(import.meta.dirname, '../..')
const port = Number(process.env.PORT) || 5210
// The installed program is one folder: this file with the web pages next to it.
const web = typeof __VERSION__ === 'string' ? join(import.meta.dirname, 'web') : join(root, 'web/dist')
const { app, backups, remote, updates } = buildApp(process.env.VEILORA_DATA || join(root, 'data'), { port, web })

try {
  await app.listen({ port, host: '0.0.0.0' })
} catch (e) {
  shell?.postMessage({ type: 'failed', code: (e as NodeJS.ErrnoException).code ?? 'error' })
  // Gives the message time to leave before the process ends.
  if (shell) await new Promise((r) => setTimeout(r, 300))
  if ((e as NodeJS.ErrnoException).code !== 'EADDRINUSE') throw e
  console.error(`端口 ${port} 已被占用，系统可能已经在运行。 / Port ${port} is in use; the system may already be running.`)
  process.exit(1)
}
console.log(`\n  Veilora\n  本机 / This computer:  http://localhost:${port}`)
for (const ip of lanAddresses()) console.log(`  局域网 / Network:      http://${ip}:${port}`)

remote.start()
const tick = () => {
  backups.tick().catch((e) => console.error('backup', e))
  updates.tick()
}
setTimeout(tick, 5000)
setInterval(tick, 10 * 60000)
const stop = () => app.close().then(() => process.exit(0))
for (const s of ['SIGINT', 'SIGTERM'] as const) process.once(s, stop)
shell?.on('message', ({ data }) => { if (data.type === 'stop') stop() })
shell?.postMessage({ type: 'ready' })

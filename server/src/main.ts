import { join, resolve } from 'node:path'
import { buildApp, lanAddresses } from './app.ts'

const root = resolve(import.meta.dirname, '../..')
const port = Number(process.env.PORT) || 5210
const { app, backups, remote } = buildApp(process.env.VEILORA_DATA || join(root, 'data'), { port, web: join(root, 'web/dist') })

try {
  await app.listen({ port, host: '0.0.0.0' })
} catch (e) {
  if ((e as NodeJS.ErrnoException).code !== 'EADDRINUSE') throw e
  console.error(`端口 ${port} 已被占用，系统可能已经在运行。 / Port ${port} is in use; the system may already be running.`)
  process.exit(1)
}
console.log(`\n  Veilora\n  本机 / This computer:  http://localhost:${port}`)
for (const ip of lanAddresses()) console.log(`  局域网 / Network:      http://${ip}:${port}`)

remote.start()
const tick = () => backups.tick().catch((e) => console.error('backup', e))
setTimeout(tick, 5000)
setInterval(tick, 10 * 60000)
for (const s of ['SIGINT', 'SIGTERM'] as const) process.once(s, () => app.close().then(() => process.exit(0)))

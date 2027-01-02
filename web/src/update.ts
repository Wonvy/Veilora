import { reactive } from 'vue'
import { get, post } from './api'
import { app } from './store'

/** What the owner sees of updates: the status bar, the dialog and the settings page share it. */
export const update = reactive({ data: null as any, open: false })
let poll = 0

function show(x: any) {
  update.data = x
  app.update = x.found && !x.skipped ? x.found.version : ''
  if (x.state === 'downloading' || x.state === 'installing') follow(x.version)
}
export const loadUpdate = async () => show(await get('/api/update'))
export const checkUpdate = async () => show(await post('/api/update/check'))
export const installUpdate = async () => show(await post('/api/update/install'))
export const downloadInstaller = async () => show(await post('/api/update/installer'))
export const skipUpdate = async () => show(await post('/api/update/skip', { version: update.data.found.version }))

export function formatBytes(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return '0 B'
  if (n < 1024) return `${n} B`
  if (n < 1024 * 1024) return `${Math.round(n / 1024)} KB`
  return `${(n / (1024 * 1024)).toFixed(2)} MB`
}

/** Goes on when the dialog is closed, because the page has to be loaded again once the server is back. */
function follow(before: string) {
  if (poll) return
  poll = window.setInterval(async () => {
    // The server is away while it restarts or hands over to the installer, so errors here are expected.
    const x = await get('/api/update').catch(() => null)
    if (!x || !poll) return
    if (x.version !== before) return location.reload()
    if (x.state === 'idle' && x.failed && !x.error) return location.assign('/settings/update')
    if (x.state === 'idle' || x.state === 'ready') { clearInterval(poll); poll = 0 }
    show(x)
  }, 450)
}

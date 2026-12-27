import { t } from './i18n'
import { toast } from './store'

/** Browsers offer the clipboard only on https or this computer; over the shop network the old way is all there is. */
export async function copy(text: string) {
  try { await navigator.clipboard.writeText(text) } catch {
    const box = document.createElement('textarea'), before = document.activeElement as HTMLElement | null
    box.value = text
    box.style.cssText = 'position:fixed;opacity:0'
    document.body.append(box)
    box.select()
    const ok = document.execCommand('copy')
    box.remove()
    before?.focus()
    if (!ok) return toast(text)
  }
  toast(t('copied'))
}

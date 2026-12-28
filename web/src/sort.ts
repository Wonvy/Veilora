import { nextTick, onUnmounted, ref, type Ref } from 'vue'

/**
 * Puts a column of links in another order: drag with a mouse, hold and drag with a finger, or Alt with the arrow keys.
 * The order is kept on this device. Each link carries its key as `data-sort`.
 */
export function useSort(store: string, keys: string[]) {
  const read = (): string[] => { try { const x = JSON.parse(localStorage.getItem(store) ?? '[]'); return Array.isArray(x) ? x : [] } catch { return [] } }
  // Links added by a later version follow in their usual place at the end.
  const kept = [...new Set(read())].filter((k) => keys.includes(k))
  const order: Ref<string[]> = ref([...kept, ...keys.filter((k) => !kept.includes(k))])
  /** The link that is held, and how far it is from its place. */
  const held = ref(''), shift = ref(0)
  let from: { key: string; box: HTMLElement; y: number; grab: number; touch: boolean; before: string[] } | null = null
  let timer = 0, dragged = false
  const save = () => localStorage.setItem(store, JSON.stringify(order.value))
  const find = (key: string) => from?.box.querySelector<HTMLElement>(`[data-sort="${key}"]`)

  function put(key: string, to: number) {
    const list = order.value.filter((k) => k !== key)
    list.splice(to, 0, key)
    order.value = list
  }
  async function place(y: number) {
    if (!from) return
    const { key, grab } = from, el = find(key)
    if (!el) return
    const middle = y - grab + el.offsetHeight / 2
    // Links this person does not have keep their place in the list, but nothing is measured against them.
    const others = order.value.filter((k) => k !== key), next = others.find((k) => { const r = find(k)?.getBoundingClientRect(); return r && r.top + r.height / 2 >= middle })
    const to = next ? others.indexOf(next) : others.length
    if (to !== order.value.indexOf(key)) { put(key, to); await nextTick() }
    const now = find(key)
    if (from && now) shift.value += y - grab - now.getBoundingClientRect().top
    await nextTick()
  }
  const start = () => { if (from) { held.value = from.key; dragged = true } }
  function move(e: PointerEvent) {
    if (!from) return
    if (!held.value) {
      if (Math.abs(e.clientY - from.y) < 6) return
      // A finger that moves at once wants to scroll.
      if (from.touch) return end()
      start()
    }
    place(e.clientY)
  }
  function end() {
    clearTimeout(timer)
    if (held.value) save()
    from = null; held.value = ''; shift.value = 0
    removeEventListener('pointermove', move); removeEventListener('pointerup', end); removeEventListener('pointercancel', undo); removeEventListener('keydown', key)
  }
  function undo() { if (from && held.value) order.value = from.before; end() }
  const key = (e: KeyboardEvent) => { if (e.key === 'Escape' && held.value) undo() }
  onUnmounted(end)

  /** Listeners for the element around the links. */
  const on = {
    pointerdown(e: PointerEvent) {
      dragged = false
      const el = (e.target as Element).closest<HTMLElement>('[data-sort]')
      if (!el || e.button !== 0 || from) return
      const touch = e.pointerType === 'touch'
      from = { key: el.dataset.sort!, box: e.currentTarget as HTMLElement, y: e.clientY, grab: e.clientY - el.getBoundingClientRect().top, touch, before: [...order.value] }
      if (touch) timer = window.setTimeout(start, 350)
      addEventListener('pointermove', move); addEventListener('pointerup', end); addEventListener('pointercancel', undo); addEventListener('keydown', key)
    },
    touchmove(e: TouchEvent) { if (held.value && e.cancelable) e.preventDefault() },
    contextmenu(e: Event) { if (from?.touch) e.preventDefault() },
    dragstart(e: Event) { e.preventDefault() },
    async keydown(e: KeyboardEvent) {
      const el = (e.target as Element).closest<HTMLElement>('[data-sort]'), by = { ArrowUp: -1, ArrowDown: 1 }[e.key]
      if (!el || !by || !e.altKey) return
      e.preventDefault()
      const box = e.currentTarget as HTMLElement
      let to = order.value.indexOf(el.dataset.sort!) + by
      while (order.value[to] && !box.querySelector(`[data-sort="${order.value[to]}"]`)) to += by
      if (to < 0 || to >= order.value.length) return
      put(el.dataset.sort!, to)
      save()
      await nextTick()
      el.focus()
    },
  }
  /** The click that ends a drag opens nothing. */
  const click = (e: MouseEvent) => { if (dragged && e.detail) e.preventDefault(); dragged = false }
  return { order, held, shift, on, click }
}

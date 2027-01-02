import { computed, nextTick, onUnmounted, ref, type ComputedRef } from 'vue'
import { may } from './store'

export interface ColumnDef {
  key: string
  name: string
  sort?: string
  all?: boolean
  on?: boolean
}

/**
 * Per-table customizable column visibility and drag-and-drop header ordering, persisted per device.
 */
export function createColumns<T extends ColumnDef>(storeKey: string, defs: readonly T[], filter?: (c: T) => boolean) {
  const orderKey = `${storeKey}_order`
  const allKeys = defs.map((c) => c.key)
  const usual = defs.filter((c) => c.on !== false).map((c) => c.key)
  const readList = (k: string, fallback: string[]) => {
    try {
      const l = JSON.parse(localStorage.getItem(k) ?? 'null')
      return Array.isArray(l) ? l.filter((x): x is string => typeof x === 'string') : fallback
    } catch {
      return fallback
    }
  }
  const normalizeOrder = (raw: string[]) => {
    const kept = [...new Set(raw)].filter((k) => allKeys.includes(k))
    return [...kept, ...allKeys.filter((k) => !kept.includes(k))]
  }

  const chosen = ref<string[]>(readList(storeKey, usual).filter((k) => allKeys.includes(k)))
  const order = ref<string[]>(normalizeOrder(readList(orderKey, allKeys)))
  const byKey = new Map(defs.map((c) => [c.key, c]))

  const offered = computed<T[]>(() => {
    const allowed = (c: T) => (!filter || filter(c))
    return order.value.map((k) => byKey.get(k)!).filter(allowed)
  })
  const columns = computed<T[]>(() => offered.value.filter((c) => chosen.value.includes(c.key)))
  const isUsual = computed(() =>
    chosen.value.length === usual.length &&
    usual.every((k) => chosen.value.includes(k)) &&
    allKeys.every((k, i) => order.value[i] === k),
  )

  function has(key: string) {
    return chosen.value.includes(key)
  }
  function toggleColumn(key: string) {
    chosen.value = chosen.value.includes(key) ? chosen.value.filter((k) => k !== key) : [...chosen.value, key]
    localStorage.setItem(storeKey, JSON.stringify(chosen.value))
  }
  function moveColumn(key: string, beforeKey: string | null) {
    const list = order.value.filter((k) => k !== key)
    const idx = beforeKey ? list.indexOf(beforeKey) : -1
    if (idx >= 0) list.splice(idx, 0, key)
    else list.push(key)
    order.value = list
  }
  function saveOrder() {
    localStorage.setItem(orderKey, JSON.stringify(order.value))
  }
  function usualColumns() {
    chosen.value = [...usual]
    order.value = [...allKeys]
    localStorage.removeItem(storeKey)
    localStorage.removeItem(orderKey)
  }

  /** Horizontal drag-to-reorder composable for table headers carrying `data-col="<key>"`. */
  function useColumnDrag(visibleCols: ComputedRef<T[]> = columns) {
    const dragging = ref('')
    let drag: { key: string; tr: HTMLElement; startX: number; before: string[] } | null = null
    let didDrag = false

    const findTh = (tr: HTMLElement, key: string) => tr.querySelector<HTMLElement>(`th[data-col="${key}"]`)

    function onMove(e: PointerEvent) {
      if (!drag) return
      if (!dragging.value) {
        if (Math.abs(e.clientX - drag.startX) < 6) return
        dragging.value = drag.key
        didDrag = true
        document.body.style.cursor = 'grabbing'
      }
      const vis = visibleCols.value.map((c) => c.key)
      const others = vis.filter((k) => k !== drag!.key)
      const nextKey = others.find((k) => {
        const r = findTh(drag!.tr, k)?.getBoundingClientRect()
        return r && e.clientX <= r.left + r.width / 2
      })
      const curIdx = vis.indexOf(drag.key)
      const targetIdx = nextKey ? others.indexOf(nextKey) : others.length
      if (targetIdx !== curIdx) {
        if (nextKey) {
          moveColumn(drag.key, nextKey)
        } else {
          // Place immediately after the last visible column so hidden columns stay undisturbed.
          const lastVis = others.at(-1)
          const list = order.value.filter((k) => k !== drag!.key)
          const afterIdx = lastVis ? list.indexOf(lastVis) + 1 : list.length
          list.splice(afterIdx, 0, drag.key)
          order.value = list
        }
      }
    }
    function finish(save: boolean) {
      if (dragging.value && save) saveOrder()
      drag = null
      dragging.value = ''
      document.body.style.cursor = ''
      removeEventListener('pointermove', onMove)
      removeEventListener('pointerup', onUp)
      removeEventListener('pointercancel', onCancel)
      removeEventListener('keydown', onKey)
    }
    const onUp = () => finish(true)
    const onCancel = () => { if (drag && dragging.value) order.value = drag.before; finish(false) }
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape' && dragging.value) onCancel() }
    onUnmounted(() => finish(false))

    const on = {
      pointerdown(e: PointerEvent) {
        didDrag = false
        if (e.button !== 0 || drag) return
        if ((e.target as Element).closest('input')) return
        const th = (e.target as Element).closest<HTMLElement>('th[data-col]')
        if (!th || !th.parentElement) return
        const key = th.dataset.col!
        if (!allKeys.includes(key)) return
        drag = { key, tr: th.parentElement, startX: e.clientX, before: [...order.value] }
        addEventListener('pointermove', onMove)
        addEventListener('pointerup', onUp)
        addEventListener('pointercancel', onCancel)
        addEventListener('keydown', onKey)
      },
      dragstart(e: Event) { e.preventDefault() },
      async keydown(e: KeyboardEvent) {
        if (!e.altKey || (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight')) return
        const th = (e.target as Element).closest<HTMLElement>('th[data-col]')
        if (!th) return
        const key = th.dataset.col!, vis = visibleCols.value.map((c) => c.key)
        const i = vis.indexOf(key), j = i + (e.key === 'ArrowLeft' ? -1 : 1)
        if (i < 0 || j < 0 || j >= vis.length) return
        e.preventDefault()
        if (j < i) moveColumn(key, vis[j])
        else {
          const list = order.value.filter((k) => k !== key)
          list.splice(list.indexOf(vis[j]) + 1, 0, key)
          order.value = list
        }
        saveOrder()
        await nextTick()
        th.parentElement?.querySelector<HTMLElement>(`th[data-col="${key}"]`)?.focus()
      },
    }
    const click = (e: MouseEvent) => {
      if (didDrag) {
        e.preventDefault()
        e.stopPropagation()
        didDrag = false
      }
    }
    return { dragging, on, click }
  }

  return { defs, chosen, order, offered, columns, isUsual, has, toggleColumn, usualColumns, useColumnDrag }
}

/** Columns the client list can show besides the name: text, the sort it offers, and whether it is only for those who see everyone's clients. */
export const COLUMNS: ColumnDef[] = [
  { key: 'stage', name: 'f.stage', on: true }, { key: 'phone', name: 'f.phone', on: true }, { key: 'wechat', name: 'f.wechat', on: false }, { key: 'partner_name', name: 'f.partner_name', on: false },
  { key: 'source', name: 'f.source_id', sort: 'source', on: true }, { key: 'referrer', name: 'f.referrer_id', on: false }, { key: 'shop', name: 'f.partner_shop', on: false }, { key: 'staff', name: 'f.partner_staff_id', on: false },
  { key: 'wedding', name: 'f.wedding_date', sort: 'wedding', on: true }, { key: 'owner', name: 'f.owner_id', sort: 'owner', all: true, on: true }, { key: 'creator', name: 'f.creator', all: true, on: false },
  { key: 'created', name: 'created', sort: 'added', on: true }, { key: 'updated', name: 'updated', sort: 'recent', on: false }, { key: 'notes', name: 'f.notes', on: false },
]

export const customerColumns = createColumns('customer_columns', COLUMNS, (c) => !c.all || may('customers.all'))
export const { offered, columns, isUsual, toggleColumn, usualColumns } = customerColumns

/** Customizable columns on the fitting table (date and name stay pinned on the left; open action stays on the right). */
export const FITTING_COLUMNS: ColumnDef[] = [
  { key: 'phone', name: 'f.phone', on: true },
  { key: 'wedding_date', name: 'f.wedding_date', on: true },
  { key: 'channel', name: 'fit.channel', on: true },
  { key: 'time', name: 'fit.time', on: true },
  { key: 'reporter_id', name: 'f.reporter_id', on: true },
  { key: 'stylist_id', name: 'f.stylist_id', on: true },
  { key: 'note', name: 'f.notes', on: true },
  { key: 'result', name: 'f.result', on: true },
]

export const fittingColumns = createColumns('fitting_columns', FITTING_COLUMNS)

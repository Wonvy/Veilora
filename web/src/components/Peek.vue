<script setup lang="ts">
/** Who is behind an entry of the calendar, shown beside it while the mouse rests there. It never takes the mouse itself, so the entries below stay within reach. */
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import Chips from './Chips.vue'
import { timeLabel } from '../fittings'
import { money } from '../goods'
import { appointment, date, t } from '../i18n'
import { formatPhone } from '../search'
import { sourceName } from '../store'

const props = defineProps<{ entry: any; client?: any; order?: any; fitting?: any; at: DOMRect }>()
const emit = defineEmits<{ close: [] }>()
const card = ref<HTMLElement>()
const RES_COLOR: Record<string, string> = { booked: 'blue', done: 'teal', won: 'green', tried: 'pink', left: 'orange', noshow: 'red', cancelled: 'gray' }
const fitResult = computed(() => (props.fitting?.result ? t(`fit.r_${props.fitting.result}`) : ''))
const fitColor = computed(() => RES_COLOR[props.fitting?.result ?? ''] ?? 'gray')
const visit = computed(() => (props.entry.type === 'appointment' ? props.client?.appointments.find((a: any) => a.status === 'booked' && a.date === props.entry.date && a.time === props.entry.time) : null))
const rows = computed(() => {
  const c = props.client, o = props.order, f = props.fitting, list: [string, string][] = []
  if (f) {
    list.push(
      [t('f.phone'), formatPhone(f.phone)],
      [t('f.wedding_date'), f.wedding_tbd ? t('fit.tbd') : date(f.wedding_date)],
      [t('fit.channel'), f.channel],
      [t('f.stylist_id'), f.stylist],
      [t('f.reporter_id'), f.reporter || f.reporter_name],
    )
  }
  if (o) {
    list.push([t('order.goods'), o.items.map((i: any) => i.name + (i.qty > 1 ? ` × ${i.qty}` : '')).join(' · ')])
    if (o.pickup_date) list.push([t('cal.pickup'), date(o.pickup_date)], [t('cal.return'), date(o.return_date)])
  }
  if (c) list.push([t('f.phone'), formatPhone(c.phone)], [t('f.wechat'), c.wechat], [t('f.partner_name'), c.partner_name], [t('f.wedding_date'), props.entry.type === 'wedding' ? '' : date(c.wedding_date)],
    [t('f.source_id'), c.source_name ? sourceName({ code: c.source_code, name: c.source_name }) : ''], [t('f.owner_id'), c.owner_name])
  return list.filter((x) => x[1])
})
const noteText = computed(() => props.fitting?.note || props.client?.notes || '')
const whenText = computed(() => [date(props.entry.date), timeLabel(props.fitting?.time ?? props.entry.time ?? '')].filter(Boolean).join(' '))
const owed = computed(() => (props.order ? props.order.due - props.order.paid : 0))
const key = (e: KeyboardEvent) => { if (e.key === 'Escape') emit('close') }
const close = () => emit('close')
onMounted(async () => {
  const el = card.value!, a = props.at, room = 10
  el.showPopover()
  await nextTick()
  const w = el.offsetWidth, h = el.offsetHeight
  let x = a.right + room, y = a.top - 12
  if (a.width > 400) { x = a.left; y = a.bottom + h + room > innerHeight ? a.top - h - 6 : a.bottom + 6 }
  else if (x + w > innerWidth - 8) x = a.left - w - room
  el.style.left = `${Math.max(8, Math.min(x, innerWidth - w - 8))}px`
  el.style.top = `${Math.max(8, Math.min(y, innerHeight - h - 8))}px`
  addEventListener('keydown', key)
  addEventListener('scroll', close, { capture: true, passive: true })
})
onUnmounted(() => { removeEventListener('keydown', key); removeEventListener('scroll', close, { capture: true }) })
</script>
<template>
  <div ref="card" class="peek" popover="manual" role="tooltip">
    <p class="top">
      <b>{{ entry.name }}</b>
      <span v-if="fitResult" class="chip" :class="`c-${fitColor}`">{{ fitResult }}</span>
      <Chips v-else :stage="client?.stage ?? entry.stage" :tags="client?.tag_ids" />
    </p>
    <p class="what"><span class="chip" :class="`e-${entry.type}`">{{ appointment(entry) }}</span><span class="num">{{ whenText }}</span></p>
    <p v-if="visit?.note" class="small muted text">{{ visit.note }}</p>
    <dl v-if="rows.length"><template v-for="[k, v] in rows" :key="k"><dt>{{ k }}</dt><dd class="num">{{ v }}</dd></template></dl>
    <p v-if="owed > 0" class="owed">{{ t('order.unpaid_balance', { amount: money(owed) }) }}</p>
    <p v-if="noteText" class="small muted text notes">{{ noteText }}</p>
  </div>
</template>
<style scoped>
.peek { position: fixed; inset: auto; width: 296px; margin: 0; padding: 15px 17px; border: 0; border-radius: var(--r-l); background: var(--surface); color: var(--ink); box-shadow: var(--lift), 0 0 0 1px var(--line); pointer-events: none; }
.peek > * + * { margin-top: 10px; }
.top { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 10px; } .top b { font: 700 16.5px/1.3 var(--display); overflow-wrap: anywhere; }
.what { display: flex; align-items: center; gap: 10px; font-size: 13px; }
dl { display: grid; grid-template-columns: auto 1fr; gap: 5px 14px; padding-top: 10px; border-top: 1px solid var(--line); font-size: 13px; }
dt { color: var(--muted); } dd { margin: 0; text-align: right; overflow-wrap: anywhere; }
.owed { color: var(--bad); font-size: 13px; }
.text { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; overflow: hidden; white-space: pre-wrap; overflow-wrap: anywhere; }
.notes { padding-top: 10px; border-top: 1px solid var(--line); }
</style>

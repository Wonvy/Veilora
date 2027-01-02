<script setup lang="ts">
/** A day, or a month, typed or chosen from a calendar in our own look. Touch screens keep the system's picker, as with drop-down menus. */
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { addDays, addMonths, iso, readDay, weeks } from '../days'
import { date, dayLabel, monthLabel, monthShort, t, weekday, yearLabel } from '../i18n'
import { touching } from '../store'
import Icon from './Icon.vue'
const props = defineProps<{ modelValue: string | null; label: string; month?: boolean; min?: string; max?: string; required?: boolean; /** Opens by itself, where a text turned into this field. */ auto?: boolean }>()
const emit = defineEmits<{ 'update:modelValue': [v: string] }>()
const root = ref<HTMLElement>(), input = ref<HTMLInputElement>(), pop = ref<HTMLElement>()
const value = computed(() => props.modelValue ?? '')
const show = (v: string) => (!v ? '' : props.month ? monthLabel(`${v}-01`) : date(v))
const text = ref(show(value.value)), open = ref(false), today = ref(iso(new Date()))
/** The month in view, the day the arrow keys are on, and whether months are offered instead of days. */
const view = ref(''), at = ref(''), months = ref(false)
const early = (v: string) => !!props.min && v < props.min.slice(0, v.length)
const late = (v: string) => !!props.max && v > props.max.slice(0, v.length)
const reset = () => { text.value = show(value.value); check() }
function check() {
  const typed = text.value.trim(), v = typed === show(value.value) ? value.value : readDay(typed, props.month)
  input.value?.setCustomValidity(!typed ? '' : !v ? t(props.month ? 'date.bad_month' : 'date.bad') : early(v) ? t('date.early', { date: show(props.min!) }) : late(v) ? t('date.late', { date: show(props.max!) }) : '')
  return v
}
watch([value, () => props.min, () => props.max, () => show(value.value)], reset)
const native = ref<HTMLInputElement>()
onMounted(() => {
  check()
  if (!props.auto) return
  if (native.value) { native.value.focus(); try { native.value.showPicker() } catch { /* the field itself can still be used */ } }
  else { input.value!.focus(); input.value!.select(); reveal() }
})
function choose(v: string) { if (v !== value.value) emit('update:modelValue', v); text.value = show(v); close(); nextTick(reset) }
/** A slip of the pen stays visible in a form, which then cannot be saved. A filter goes back to what it was. */
function commit() {
  const v = check()
  if ((v && !early(v) && !late(v)) || !text.value.trim()) { if (v !== value.value) emit('update:modelValue', v); nextTick(reset) }
  else if (!input.value!.form) reset()
}
function typing() { const v = check(); if (v && open.value) look(v) }
function look(v: string) { view.value = v.slice(0, 7); at.value = props.month ? view.value : v }
function place() {
  const a = input.value!.getBoundingClientRect(), p = pop.value
  if (!p) return
  const below = a.bottom + 6 + p.offsetHeight <= innerHeight - 8 || a.top < p.offsetHeight + 14
  p.style.left = `${Math.max(8, Math.min(a.left, innerWidth - p.offsetWidth - 8))}px`
  p.style.top = `${Math.max(8, below ? Math.min(a.bottom + 6, innerHeight - p.offsetHeight - 8) : a.top - p.offsetHeight - 6)}px`
}
const outside = (e: Event) => { if (!root.value?.contains(e.target as Node)) close() }
async function reveal() {
  if (open.value) return
  today.value = iso(new Date())
  look(value.value || (props.min && props.min > today.value ? props.min : today.value))
  months.value = !!props.month
  open.value = true
  await nextTick()
  if (!pop.value) return
  pop.value.showPopover()
  place()
  addEventListener('pointerdown', outside, true); addEventListener('scroll', place, true); addEventListener('resize', place)
}
function close() {
  open.value = false
  removeEventListener('pointerdown', outside, true); removeEventListener('scroll', place, true); removeEventListener('resize', place)
}
onUnmounted(close)
watch([months, view], () => nextTick(place))
const go = (n: number) => { view.value = addMonths(view.value, months.value ? n * 12 : n); at.value = props.month || months.value ? view.value : `${view.value}-01` }
const grid = computed(() => (months.value ? Array.from({ length: 12 }, (_, i) => `${view.value.slice(0, 4)}-${String(i + 1).padStart(2, '0')}`) : weeks(view.value)))
const now = computed(() => (props.month ? today.value.slice(0, 7) : today.value))
function pick(v: string) {
  if (v.length === 7 && !props.month) { look(`${v}-01`); months.value = false; focusCell(); return }
  choose(v); input.value!.focus()
}
const focusCell = async () => { await nextTick(); pop.value?.querySelector<HTMLElement>('.cells [tabindex="0"]')?.focus() }
async function enter() { await reveal(); focusCell() }
function move(e: KeyboardEvent) {
  const step = ({ ArrowLeft: -1, ArrowRight: 1, ArrowUp: months.value ? -3 : -7, ArrowDown: months.value ? 3 : 7 } as Record<string, number>)[e.key]
  const page = ({ PageUp: -1, PageDown: 1 } as Record<string, number>)[e.key]
  if (!step && !page) return
  e.preventDefault()
  if (page) go(page)
  else if (months.value) at.value = view.value = addMonths(view.value, step)
  else look(addDays(at.value, step))
  focusCell()
}
const esc = (e: KeyboardEvent) => { if (!open.value) return; e.preventDefault(); e.stopPropagation(); close(); input.value!.focus() }
const left = (e: FocusEvent) => { if (e.relatedTarget && !root.value!.contains(e.relatedTarget as Node)) close() }
</script>
<template>
  <div v-if="touching" class="date"><input ref="native" class="input" :class="{ set: value }" :type="month ? 'month' : 'date'" :value="value" :min="min" :max="max" :required="required" :aria-label="label" @change="emit('update:modelValue', ($event.target as HTMLInputElement).value)" /></div>
  <div v-else ref="root" class="date" @keydown.esc="esc" @focusout="left">
    <input ref="input" v-model="text" class="input" :class="{ set: value }" type="text" autocomplete="off" maxlength="30" :required="required" :aria-label="label" aria-haspopup="dialog" :aria-expanded="open" :placeholder="t(month ? 'date.month' : 'date.day')"
      @click="reveal" @input="typing" @change="commit" @keydown.down.prevent="enter" @keydown.enter="close" />
    <Icon name="calendar" />
    <div v-if="open" ref="pop" class="pop" popover="manual" role="dialog" :aria-label="label" @mousedown.prevent>
      <header><button type="button" class="btn bare" :aria-label="t('prev')" @click="go(-1)"><Icon name="back" /></button>
        <b v-if="months" class="title">{{ yearLabel(`${view}-01`) }}</b><button v-else type="button" class="btn bare title" :title="t('date.month')" @click="months = true">{{ monthLabel(`${view}-01`) }}</button>
        <button type="button" class="btn bare" :aria-label="t('next')" @click="go(1)"><Icon name="next" /></button></header>
      <div class="cells" :class="{ months }" @keydown="move">
        <template v-if="!months"><span v-for="d in grid.slice(0, 7)" :key="`w${d}`" class="wd">{{ weekday(d) }}</span></template>
        <button v-for="d in grid" :key="d" type="button" class="cell num" :class="{ out: !months && !d.startsWith(view), today: d === now || (months && d === today.slice(0, 7)), on: d === value || (months && d === value.slice(0, 7)) }"
          :disabled="early(d) || late(d)" :tabindex="d === (months ? view : at) ? 0 : -1" :aria-pressed="d === value" :aria-label="months ? monthLabel(`${d}-01`) : dayLabel(d)" @click="pick(d)">{{ months ? monthShort(`${d}-01`) : +d.slice(8) }}</button>
      </div>
      <footer><button v-if="!required" type="button" class="btn bare" :disabled="!value && !text" @click="choose('')">{{ t('date.clear') }}</button>
        <button type="button" class="btn bare now" :disabled="early(now) || late(now)" @click="choose(now)">{{ t(month ? 'date.this_month' : 'today') }}</button></footer>
    </div>
  </div>
</template>
<style scoped>
.date { position: relative; display: block; }
.date:not([data-touch] *) > .input { padding-right: 36px; text-overflow: ellipsis; }
.date > svg { position: absolute; right: 11px; top: 50%; width: 16px; height: 16px; translate: 0 -50%; color: var(--muted); pointer-events: none; transition: color .15s; }
.date:is(:hover, :focus-within) > svg { color: var(--accent); }
.pop { position: fixed; inset: auto; margin: 0; width: 292px; max-width: calc(100vw - 16px); padding: 12px; border: 0; border-radius: var(--r-l); background: var(--surface); color: var(--ink); box-shadow: var(--lift), 0 0 0 1px var(--line); font-size: 14px; }
.pop:popover-open { animation: rise .16s ease-out; }
header, footer { display: flex; align-items: center; justify-content: space-between; }
header { margin-bottom: 6px; }
.title { font: 600 16px/1.5 var(--display); letter-spacing: .03em; color: var(--ink); }
.cells { display: grid; grid-template-columns: repeat(7, 1fr); gap: 2px; justify-items: center; }
.cells.months { grid-template-columns: repeat(3, 1fr); gap: 6px; padding: 6px 0; justify-items: stretch; }
.wd { padding: 4px 0; color: var(--muted); font-size: 12px; white-space: nowrap; }
.cell { width: 36px; height: 36px; padding: 0; border: 0; border-radius: var(--r-s); background: none; transition: background .15s, color .15s; }
.months .cell { width: auto; height: 46px; border-radius: var(--r); }
.cell:hover:not(:disabled) { background: var(--hi); }
.out { color: var(--muted); opacity: .55; }
.cell:disabled { opacity: .3; }
.today { color: var(--accent); font-weight: 600; box-shadow: inset 0 0 0 1px var(--line); }
.on, .cell.on:hover:not(:disabled) { background: var(--fill); color: var(--on-fill); font-weight: 600; opacity: 1; box-shadow: none; }
footer { margin-top: 6px; } .now { margin-left: auto; color: var(--accent); }
</style>

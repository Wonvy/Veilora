<script setup lang="ts">
/** What one person has to do, for a phone held in one hand: the day, the client, and one tap for how it went. */
import { computed, ref, watch } from 'vue'
import { get, post } from '../api'
import { addDays } from '../days'
import { patch, RESULTS, timeLabel, type Fitting } from '../fittings'
import { date, dayLabel, t } from '../i18n'
import { app, may, useAction, useLoad } from '../store'
import Modal from './Modal.vue'
const emit = defineEmits<{ edit: [f: Fitting] }>()
const { data, error, load } = useLoad(() => get<{ today: string; items: Fitting[] }>('/api/fittings/mine'))
defineExpose({ load })
const { busy, run } = useAction()
// Told once: the mark stays while the page is open.
const fresh = ref(new Set<number>())
watch(data, (d) => d?.items.filter((f) => !f.seen && f.stylist_id === app.user!.id && !fresh.value.has(f.id)).forEach((f) => { fresh.value.add(f.id); post(`/api/fittings/${f.id}/seen`).catch(() => {}) }))
const groups = computed(() => {
  const d = data.value
  if (!d) return []
  const by = (key: string, title: string, on: (f: Fitting) => boolean) => ({ key, title, items: d.items.filter(on) }), next = addDays(d.today, 1)
  return [
    by('again', t('fit.again'), (f) => f.result === 'noshow'),
    by('open', t('fit.open'), (f) => f.date < d.today && f.result === 'booked'),
    by('today', `${t('today')} · ${dayLabel(d.today)}`, (f) => f.date === d.today && f.result !== 'noshow'),
    by('tomorrow', `${t('tomorrow')} · ${dayLabel(next)}`, (f) => f.date === next && f.result !== 'noshow'),
    by('later', t('fit.after'), (f) => f.date > next && f.result !== 'noshow'),
  ].filter((g) => g.items.length || ['today', 'tomorrow'].includes(g.key))
})
const picking = ref<Fitting | null>(null)
const set = async (f: Fitting, result: string) => { if (await run(() => patch(f, { result }), t('saved'))) picking.value = null; load() }
const due = (f: Fitting) => may('fittings.edit') && !!f.name && f.result === 'booked' && f.date <= data.value!.today
</script>
<template>
  <p v-if="error" class="note bad">{{ error }}</p>
  <section v-for="g in groups" :key="g.key" class="panel"><header><h2>{{ g.title }}</h2><span v-if="g.items.length" class="small muted num">{{ g.items.length }}</span></header>
    <ul><li v-for="f in g.items" :key="f.id" class="visit">
      <RouterLink class="what" :to="`/fittings/${f.id}`"><span class="time num">{{ timeLabel(f.time) || '–' }}</span>
        <span class="grow"><b :class="[`f-${f.result}`, 'who']">{{ f.name || f.note }}</b><span v-if="fresh.has(f.id)" class="new">{{ t('fit.new') }}</span>
          <span class="small muted sub">{{ [['today', 'tomorrow'].includes(g.key) ? '' : date(f.date), f.name ? f.note : '', f.wedding_date ? `${t('f.wedding_date')} ${date(f.wedding_date)}` : ''].filter(Boolean).join(' · ') }}</span></span>
        <span v-if="f.stylist_id !== app.user!.id" class="small muted">{{ f.stylist ?? t('fit.nobody') }}</span></RouterLink>
      <div v-if="due(f)" class="how"><button class="btn" :disabled="busy" @click="set(f, 'won')">{{ t('fit.r_won') }}</button><button class="btn" :disabled="busy" @click="set(f, 'tried')">{{ t('fit.b_tried') }}</button><button class="btn" :disabled="busy" @click="set(f, 'noshow')">{{ t('fit.b_noshow') }}</button><button class="btn bare" :disabled="busy" @click="picking = f">{{ t('fit.other') }}</button></div>
      <div v-else-if="f.result === 'noshow' && may('fittings.edit')" class="how two"><button class="btn main" @click="emit('edit', f)">{{ t('fit.new_day') }}</button><button class="btn bare" :disabled="busy" @click="set(f, 'cancelled')">{{ t('fit.not_coming') }}</button></div>
      <button v-else-if="f.result !== 'booked' && may('fittings.edit')" class="btn bare done" @click="picking = f">{{ t(`fit.r_${f.result}`) }}</button>
    </li></ul>
    <p v-if="!g.items.length" class="empty">{{ t('cal.none') }}</p></section>
  <Modal v-if="picking" slim :title="picking.name" @close="picking = null"><div class="stack tight"><button v-for="r in RESULTS" :key="r" class="btn" :class="{ main: r === picking.result }" :disabled="busy" @click="set(picking, r)">{{ t(`fit.r_${r}`) }}</button></div></Modal>
</template>
<style scoped>
.visit { padding: 12px 0; border-bottom: 1px solid var(--line); } .visit:last-child { border: 0; }
.what { display: flex; align-items: center; gap: 14px; width: 100%; min-height: 44px; color: var(--ink); }
.time { flex: none; width: 58px; font-size: 18px; font-weight: 600; } .who { font-size: 17px; } .sub { display: block; }
.new { margin-left: 8px; padding: 1px 8px; border-radius: var(--r-s); background: var(--fill); color: var(--on-fill); font-size: 12px; }
.how { display: grid; grid-template-columns: repeat(4, 1fr); gap: 8px; max-width: 460px; margin-top: 10px; } .how.two { grid-template-columns: 1fr 1fr; } .how .btn { padding-inline: 6px; }
.done { margin: 4px 0 0 64px; } .tight { gap: 8px; }
</style>

<script setup lang="ts">
import { reactive } from 'vue'
import { api, get } from '../../api'
import { toCents, yuan } from '../../goods'
import { t } from '../../i18n'
import { useAction, useLoad } from '../../store'
const f = reactive({ before: 1, after: 2, late_fee: 0 as number | '', reward_mode: 'off', reward_value: 0 as number | '', first_only: true })
let filled = false
const { data, error } = useLoad(async () => { const r = await get('/api/rental'); if (!filled) { Object.assign(f, r, { late_fee: yuan(r.late_fee), reward_value: r.reward_mode === 'fixed' ? yuan(r.reward_value) : r.reward_value }); filled = true } return r })
const { busy, run } = useAction()
const save = () => run(() => api('PUT', '/api/rental', { ...f, late_fee: toCents(f.late_fee), reward_value: f.reward_mode === 'fixed' ? toCents(f.reward_value) : Number(f.reward_value) }), t('saved'))
</script>
<template>
  <p v-if="error" class="note bad">{{ error }}</p>
  <form v-if="data" class="stack" @submit.prevent="save">
    <section class="panel pad stack"><h2>{{ t('rental.buffer') }}</h2><p class="small muted">{{ t('rental.buffer_note') }}</p><div class="grid2"><label class="field"><span>{{ t('f.before') }}</span><input v-model.number="f.before" class="input" type="number" min="0" max="30" required /></label><label class="field"><span>{{ t('f.after') }}</span><input v-model.number="f.after" class="input" type="number" min="0" max="30" required /></label></div>
      <label class="field"><span>{{ t('f.late_fee') }}</span><input v-model="f.late_fee" class="input" type="number" min="0" step="0.01" /></label><p class="small muted">{{ t('rental.late_note') }}</p></section>
    <section class="panel pad stack"><h2>{{ t('nav.rewards') }}</h2><p class="small muted">{{ t('rental.reward_note') }}</p><div class="grid2"><label class="field"><span>{{ t('f.reward_mode') }}</span><select v-model="f.reward_mode"><option v-for="x in ['off', 'fixed', 'percent', 'points']" :key="x" :value="x">{{ t(`rmode.${x}`) }}</option></select></label>
      <label v-if="f.reward_mode !== 'off'" class="field"><span>{{ t(`rmode.${f.reward_mode}_unit`) }}</span><input v-model="f.reward_value" class="input" type="number" :min="f.reward_mode === 'points' ? 1 : 0.01" :max="f.reward_mode === 'percent' ? 100 : undefined" :step="f.reward_mode === 'points' ? 1 : 0.01" required /></label></div>
      <label v-if="f.reward_mode !== 'off'" class="check"><input v-model="f.first_only" type="checkbox" />{{ t('rental.first_only') }}</label></section>
    <div><button class="btn main" :disabled="busy">{{ t('save') }}</button></div></form>
</template>

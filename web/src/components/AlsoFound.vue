<script setup lang="ts">
/** Below the results of a search: what the other table has, kept apart and named, ready to be taken over. */
import { ref, watch } from 'vue'
import { date, t } from '../i18n'
import { findOrigins, originLabel, type Kind, type Origin } from '../origins'
import { may } from '../store'
import Mark from './Mark.vue'
const props = defineProps<{ kind: Kind; q: string }>()
const emit = defineEmits<{ add: [o: Origin] }>()
const found = ref<Origin[]>([])
let n = 0
watch(() => [props.q, props.kind], async () => { const mine = ++n, r = await findOrigins(props.q, [props.kind], 8).catch(() => []); if (mine === n) found.value = r }, { immediate: true })
const action = props.kind === 'customer' ? t('fit.add') : t('customer.add')
const to = (o: Origin) => (o.kind === 'customer' ? `/customers/${o.id}` : `/fittings/${o.id}`)
</script>
<template>
  <section v-if="found.length" class="panel"><header><h2>{{ t(`origin.${kind}s`) }}</h2></header>
    <ul class="list"><li v-for="o in found" :key="o.id" class="line"><RouterLink :to="to(o)" class="grow"><b><Mark :text="o.name" :q="q" :span="o.span" /></b><span class="small muted">{{ [originLabel(o), o.phone, o.stylist, o.wedding_date && `${t('f.wedding_date')} ${date(o.wedding_date)}`].filter(Boolean).join(' · ') }}</span></RouterLink>
      <button v-if="may(kind === 'customer' ? 'fittings.edit' : 'customers.edit')" class="btn bare" @click="emit('add', o)">{{ action }}</button></li></ul></section>
</template>
<style scoped>
.line { display: flex; align-items: center; gap: 12px; padding: 10px 0; } .line a { display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 12px; color: var(--ink); }
</style>

<script setup lang="ts">
/** Who takes turns, in which order, how many each has had, and who is off today. */
import { reactive, ref } from 'vue'
import { api } from '../api'
import type { Person, Turn } from '../fittings'
import { t } from '../i18n'
import { useAction } from '../store'
import Modal from './Modal.vue'
const props = defineProps<{ turns: Turn[]; people: Person[]; order: number[]; today: string }>()
const emit = defineEmits<{ close: []; saved: [] }>()
interface Line { user_id: number; name: string; count: number | ''; was: number | null; off: boolean; wasOff: boolean }
const list = reactive<Line[]>([...props.turns].sort((a, b) => props.order.indexOf(a.user_id) - props.order.indexOf(b.user_id)).map((x) => ({ user_id: x.user_id, name: x.name, count: x.count, was: x.count, off: !!x.off, wasOff: !!x.off })))
const adding = ref<number | ''>('')
const { busy, run } = useAction()
const add = () => { const p = props.people.find((x) => x.id === adding.value); if (p) list.push({ user_id: p.id, name: p.name, count: '', was: null, off: false, wasOff: false }); adding.value = '' }
const move = (i: number, by: number) => { const [x] = list.splice(i, 1); list.splice(i + by, 0, x) }
const save = async () => {
  if (await run(async () => {
    // A count is sent only when it was changed here, so a client given out meanwhile still counts.
    await api('PUT', '/api/turns', { items: list.map((x) => ({ user_id: x.user_id, count: x.count === '' || x.count === x.was ? null : x.count })) })
    for (const x of list) if (x.off !== x.wasOff) await api('PUT', '/api/turns/off', { user_id: x.user_id, date: props.today, off: x.off })
  }, t('saved'))) emit('saved')
}
</script>
<template>
  <Modal :title="t('turn.title')" @close="emit('close')">
    <form id="turns" class="stack" @submit.prevent="save"><p class="small muted">{{ t('turn.note') }}</p>
      <ul class="list"><li v-for="(x, i) in list" :key="x.user_id" class="line"><b class="grow">{{ x.name }}</b>
        <label class="n"><span class="small muted">{{ t('turn.count') }}</span><input v-model.number="x.count" class="input num" type="number" min="-99" max="999" :placeholder="x.was === null ? t('turn.level') : ''" :required="x.was !== null" /></label>
        <label class="check"><input v-model="x.off" type="checkbox" />{{ t('turn.off_today') }}</label>
        <span class="moves"><button type="button" class="btn bare" :disabled="!i" :aria-label="t('turn.up')" @click="move(i, -1)">↑</button><button type="button" class="btn bare" :disabled="i === list.length - 1" :aria-label="t('turn.down')" @click="move(i, 1)">↓</button><button type="button" class="btn bare" @click="list.splice(i, 1)">{{ t('remove') }}</button></span></li></ul>
      <p v-if="!list.length" class="muted">{{ t('turn.empty') }}</p>
      <select v-model="adding" :aria-label="t('turn.add')" @change="add"><option value="">{{ t('turn.add') }}</option><option v-for="x in people.filter((p) => p.active && !list.some((l) => l.user_id === p.id))" :key="x.id" :value="x.id">{{ x.name }}</option></select></form>
    <template #footer><button form="turns" class="btn main" :disabled="busy">{{ t('save') }}</button></template></Modal>
</template>
<style scoped>
.line { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 14px; padding: 12px 0; } .n { display: flex; align-items: center; gap: 8px; } .n .input { width: 84px; } .moves { display: flex; }
</style>

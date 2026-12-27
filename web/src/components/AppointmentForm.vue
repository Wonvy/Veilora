<script setup lang="ts">
import { reactive } from 'vue'
import { api, post } from '../api'
import { APPOINTMENTS, isoDay } from '../goods'
import { t } from '../i18n'
import { useAction } from '../store'
import DateInput from './DateInput.vue'
import Modal from './Modal.vue'
const props = defineProps<{ customer: number; appointment?: any }>()
const emit = defineEmits<{ close: []; saved: [] }>()
const a = props.appointment
const f = reactive({ type: a?.type ?? 'fitting', date: a?.date ?? isoDay(), time: a?.time ?? '', note: a?.note ?? '' })
const { busy, run } = useAction()
const save = async () => { if (await run(() => (a ? api('PATCH', `/api/appointments/${a.id}`, f) : post('/api/appointments', { ...f, customer_id: props.customer })), t('saved'))) emit('saved') }
</script>
<template>
  <Modal slim :title="t(a ? 'appt.edit' : 'appt.add')" @close="emit('close')">
    <form id="appt" class="stack" @submit.prevent="save">
      <label class="field"><span>{{ t('f.appt_type') }}</span><select v-model="f.type"><option v-for="x in APPOINTMENTS" :key="x" :value="x">{{ t(`appt.${x}`) }}</option></select></label>
      <div class="grid2"><div class="field"><span>{{ t('f.date') }}</span><DateInput v-model="f.date" :label="t('f.date')" required /></div><label class="field"><span>{{ t('f.time') }}</span><input v-model="f.time" class="input" type="time" /></label></div>
      <label class="field"><span>{{ t('f.notes') }}</span><input v-model="f.note" class="input" maxlength="300" /></label></form>
    <template #footer><button form="appt" class="btn main" :disabled="busy">{{ t('save') }}</button></template></Modal>
</template>

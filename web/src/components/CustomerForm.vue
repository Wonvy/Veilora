<script setup lang="ts">
import { computed, reactive, ref } from 'vue'
import { api, ApiError, post } from '../api'
import { errorText, t } from '../i18n'
import { app, isManager, sourceName, STAGES, toast } from '../store'
import Modal from './Modal.vue'
import Picker from './Picker.vue'

const props = defineProps<{ customer?: any }>()
const emit = defineEmits<{ close: []; saved: [id: number] }>()
const c = props.customer
const f = reactive({
  name: c?.name ?? '', phone: c?.phone ?? '', wechat: c?.wechat ?? '', partner_name: c?.partner_name ?? '', wedding_date: c?.wedding_date ?? '',
  stage: c?.stage ?? 'new', source_id: c?.source_id ?? '', owner_id: c ? (c.owner_id ?? '') : app.user!.id, category_id: c?.category_id ?? '',
  tag_ids: [...(c?.tag_ids ?? [])] as number[], notes: c?.notes ?? '', next_follow_at: c?.next_follow_at ?? '',
})
const referrer = ref<{ id: number; name: string } | null>(c?.referrer_id ? { id: c.referrer_id, name: c.referrer_name } : null)
const busy = ref(false), error = ref(''), duplicate = ref(false)
const isReferral = computed(() => !!app.sources.find((s) => s.id === f.source_id)?.is_referral)
const sources = computed(() => app.sources.filter((s) => s.active || s.id === c?.source_id))
const of = (kind: string) => app.labels.filter((l) => l.kind === kind)
const toggle = (id: number) => (f.tag_ids = f.tag_ids.includes(id) ? f.tag_ids.filter((x) => x !== id) : [...f.tag_ids, id])

async function save(allow = false) {
  if (busy.value) return
  busy.value = true
  error.value = ''
  duplicate.value = false
  try {
    const body = { ...f, referrer_id: isReferral.value ? referrer.value?.id : null, version: c?.version, allow_duplicate: allow }
    const r = c ? await api('PATCH', `/api/customers/${c.id}`, body) : await post('/api/customers', body)
    toast(t('saved'))
    emit('saved', r.id)
  } catch (e) {
    error.value = errorText(e)
    duplicate.value = e instanceof ApiError && e.code === 'duplicate_phone' && e.details.can_override
  } finally { busy.value = false }
}
</script>
<template>
  <Modal :title="t(c ? 'customer.edit' : 'customer.add')" @close="emit('close')">
    <form id="customer" class="grid2" @submit.prevent="save()">
      <label class="field"><span>{{ t('f.name') }} <b>*</b></span><input v-model="f.name" class="input" required maxlength="60" autocomplete="off" /></label>
      <label class="field"><span>{{ t('f.phone') }}</span><input v-model="f.phone" class="input" type="tel" maxlength="30" autocomplete="off" /></label>
      <label class="field"><span>{{ t('f.wechat') }}</span><input v-model="f.wechat" class="input" maxlength="60" autocomplete="off" /></label>
      <label class="field"><span>{{ t('f.partner_name') }}</span><input v-model="f.partner_name" class="input" maxlength="60" autocomplete="off" /></label>
      <label class="field"><span>{{ t('f.wedding_date') }}</span><input v-model="f.wedding_date" class="input" type="date" /></label>
      <label class="field"><span>{{ t('f.stage') }}</span><select v-model="f.stage"><option v-for="s in STAGES" :key="s" :value="s">{{ t(`stage.${s}`) }}</option></select></label>
      <label class="field"><span>{{ t('f.source_id') }}</span><select v-model="f.source_id"><option value="">{{ t('unset') }}</option><option v-for="s in sources" :key="s.id" :value="s.id">{{ sourceName(s) }}</option></select></label>
      <label class="field"><span>{{ t('f.category') }}</span><select v-model="f.category_id"><option value="">{{ t('unset') }}</option><option v-for="l in of('category')" :key="l.id" :value="l.id">{{ l.name }}</option></select></label>
      <div v-if="isReferral" class="wide field"><span>{{ t('f.referrer_id') }} <b>*</b></span><Picker v-model="referrer" :exclude="c?.id" /></div>
      <div v-if="of('tag').length" class="wide field"><span>{{ t('f.tags') }}</span>
        <div class="row tags"><button v-for="l in of('tag')" :key="l.id" type="button" class="tag" :class="{ on: f.tag_ids.includes(l.id) }" :aria-pressed="f.tag_ids.includes(l.id)" @click="toggle(l.id)"><span class="chip" :class="`c-${l.color}`">{{ l.name }}</span></button></div></div>
      <label class="field"><span>{{ t('f.next_follow_at') }}</span><input v-model="f.next_follow_at" class="input" type="date" /></label>
      <label v-if="isManager()" class="field"><span>{{ t('f.owner_id') }}</span><select v-model="f.owner_id"><option value="">{{ t('unassigned') }}</option><option v-for="u in app.users" :key="u.id" :value="u.id">{{ u.name }}</option></select></label>
      <label class="field wide"><span>{{ t('f.notes') }}</span><textarea v-model="f.notes" maxlength="5000" /></label>
    </form>
    <template #footer>
      <p v-if="error" class="grow small bad" role="alert">{{ error }}</p>
      <button v-if="duplicate" type="button" class="btn" @click="save(true)">{{ t('customer.save_anyway') }}</button>
      <button type="submit" form="customer" class="btn main" :disabled="busy">{{ t('save') }}</button>
    </template>
  </Modal>
</template>
<style scoped>
.tags { gap: 6px; }
.tag { border: 0; border-radius: var(--r); padding: 4px; background: none; min-height: 32px; }
.tag.on { background: var(--sunken); } .tag.on .chip { color: var(--ink); font-weight: 600; }
</style>

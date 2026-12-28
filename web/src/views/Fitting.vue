<script setup lang="ts">
/** One visit, for the stylist standing beside the client: who it is, what was measured, and pictures of the gowns tried on. */
import { computed, onUnmounted, reactive, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { api, get, post } from '../api'
import FittingForm from '../components/FittingForm.vue'
import Icon from '../components/Icon.vue'
import { origin, timeLabel, type Fitting } from '../fittings'
import { shrink } from '../goods'
import { date, dateTime, dayLabel, errorText, t } from '../i18n'
import { ask, may, toast, useAction, useLoad } from '../store'
interface Photo { id: number; at: string; by: string | null; removable: boolean }
type Sizes = Record<string, number | string | null>
const SIZES = ['height', 'weight', 'bust', 'waist', 'hips', 'shoulder', 'shoe']
const route = useRoute(), router = useRouter()
const url = computed(() => `/api/fittings/${route.params.id}`)
const { data, error, load } = useLoad(() => get<{ item: Fitting; sizes?: Sizes | null; before?: Sizes | null; photos?: Photo[] }>(url.value))
watch(() => route.params.id, (id) => { if (id) load() })
const { busy, run } = useAction()
const f = computed(() => data.value?.item), editing = ref(false), edits = may('fittings.edit')
async function saved() { editing.value = false; await load(); if (error.value) router.replace('/fittings') }

// ---- sizes: every field is saved as soon as it is left ----
const kept = ref(false)
const draft = reactive<Record<string, string>>({})
const fill = () => { for (const k of [...SIZES, 'note']) draft[k] = String(data.value?.sizes?.[k] ?? '') }
watch(data, fill, { immediate: true })
async function put(change: Sizes) {
  try { await api('PATCH', `${url.value}/sizes`, change); data.value!.sizes = { ...data.value!.sizes, ...change }; kept.value = true } catch (e) { kept.value = false; toast(errorText(e), true); fill() }
}
const typed = (k: string) => { const v = draft[k].trim(); if (v !== String(data.value?.sizes?.[k] ?? '')) put({ [k]: v || null }) }
const written = (s: Sizes) => [...SIZES.filter((k) => s[k]).map((k) => `${t(`f.${k}`)} ${s[k]}`), s.note].filter(Boolean).join(' · ')
const again = async () => { const { date: _, ...rest } = data.value!.before!; await put(rest); fill() }
const blank = computed(() => !data.value?.sizes || !written(data.value.sizes))

// ---- pictures ----
const photos = computed(() => data.value?.photos ?? []), at = ref<number | null>(null), left = ref(0)
const shown = computed(() => (at.value === null ? null : photos.value[at.value]))
async function upload(e: Event) {
  const input = e.target as HTMLInputElement, files = [...(input.files ?? [])]
  input.value = ''
  left.value = files.length
  await run(async () => {
    try {
      for (const x of files) {
        const img = await shrink(x, 1600).catch(() => null)
        if (img) await post(`${url.value}/photos`, img); else toast(t('err.bad_image'), true)
        left.value--
      }
    } finally { left.value = 0 }
  })
  load()
}
async function drop(p: Photo) { if (await ask(t('fit.photo_ask'), t('delete'), true) && (await run(() => api('DELETE', `/api/fittings/photos/${p.id}`)))) { at.value = null; load() } }
const viewer = ref<HTMLDialogElement>()
watch(shown, (p) => { if (p) viewer.value?.open || viewer.value?.showModal(); else viewer.value?.close() }, { flush: 'post' })
const turn = (n: number) => { if (at.value !== null) at.value = (at.value + n + photos.value.length) % photos.value.length }
const keys = (e: KeyboardEvent) => { if (e.key === 'ArrowLeft') turn(-1); if (e.key === 'ArrowRight') turn(1) }
addEventListener('keydown', keys); onUnmounted(() => removeEventListener('keydown', keys))
</script>
<template>
  <div class="page">
    <p v-if="error" class="note bad">{{ error }}</p>
    <template v-if="f">
      <div class="row between"><div><h1>{{ f.name || f.note }}</h1><p class="muted">{{ [dayLabel(f.date), timeLabel(f.time), f.stylist].filter(Boolean).join(' · ') }}</p></div>
        <button v-if="edits" class="btn" @click="editing = true">{{ t('edit') }}</button></div>
      <section v-if="data!.photos" class="panel"><header><h2>{{ t('fit.photos') }}</h2><span v-if="left" class="small muted">{{ t('fit.sending', { n: left }) }}</span></header>
        <div v-if="edits" class="row shoot"><label class="btn main camera" :class="{ busy }"><Icon name="camera" />{{ t('fit.shoot') }}<input type="file" accept="image/*" capture="environment" class="sr" :disabled="busy" @change="upload" /></label>
          <label class="btn" :class="{ busy }">{{ t('fit.album') }}<input type="file" accept="image/*" multiple class="sr" :disabled="busy" @change="upload" /></label></div>
        <div v-if="photos.length" class="shots"><button v-for="(p, i) in photos" :key="p.id" :aria-label="`${t('fit.photos')} ${i + 1}`" @click="at = i"><img :src="`/api/fittings/photos/${p.id}`" alt="" loading="lazy" /></button></div>
        <p v-else class="muted none">{{ t('product.no_photos') }}</p></section>
      <section v-if="data!.sizes !== undefined" class="panel"><header><h2>{{ t('fit.sizes') }}</h2><span v-if="kept" class="small muted" role="status">{{ t('saved') }}</span></header>
        <p v-if="edits && blank && data!.before" class="row between last"><span class="small muted">{{ t('fit.last_sizes', { date: date(data!.before.date as string) }) }} {{ written(data!.before) }}</span><button class="btn" @click="again">{{ t('fit.use_last') }}</button></p>
        <div v-if="edits" class="sizes"><label v-for="k in SIZES" :key="k" class="field"><span>{{ t(`f.${k}`) }}</span><input v-model="draft[k]" class="input num" inputmode="decimal" maxlength="5" autocomplete="off" @change="typed(k)" @keydown.enter="($event.target as HTMLElement).blur()" /></label>
          <label class="field wide"><span>{{ t('f.notes') }}</span><input v-model="draft.note" class="input" maxlength="300" @change="typed('note')" @keydown.enter="($event.target as HTMLElement).blur()" /></label></div>
        <p v-else :class="{ muted: blank }">{{ blank ? t('fit.no_sizes') : written(data!.sizes!) }}</p></section>
      <section class="panel"><header><h2>{{ t('fit.info') }}</h2></header><dl class="kv"><dt>{{ t('f.result') }}</dt><dd>{{ t(`fit.r_${f.result}`) }}</dd>
        <template v-if="f.phone"><dt>{{ t('f.phone') }}</dt><dd class="num"><a v-if="!f.phone_masked" :href="`tel:${f.phone}`">{{ f.phone }}</a><template v-else>{{ f.phone }}</template></dd></template>
        <template v-if="f.wedding_date || f.wedding_tbd"><dt>{{ t('f.wedding_date') }}</dt><dd>{{ f.wedding_date ? date(f.wedding_date) : t('fit.tbd') }}</dd></template>
        <template v-if="f.channel"><dt>{{ t('fit.channel') }}</dt><dd>{{ f.channel }}</dd></template><template v-if="f.reporter || f.reporter_name"><dt>{{ t('f.reporter_id') }}</dt><dd>{{ f.reporter || f.reporter_name }}</dd></template>
        <template v-if="f.name && f.note"><dt>{{ t('f.notes') }}</dt><dd>{{ f.note }}</dd></template>
        <template v-if="origin(f)"><dt>{{ t('origin.title') }}</dt><dd><RouterLink v-if="f.customer_id && f.customer_name" :to="`/customers/${f.customer_id}`">{{ origin(f) }}</RouterLink><template v-else>{{ origin(f) }}</template></dd></template></dl></section>
      <FittingForm v-if="editing" :fitting="f" @close="editing = false" @saved="saved" />
    </template>
    <dialog ref="viewer" class="viewer" :aria-label="t('fit.photos')" @cancel.prevent="at = null" @click.self="at = null"><template v-if="shown">
      <img :src="`/api/fittings/photos/${shown.id}?size=full`" :alt="f?.name" @click="turn(1)" />
      <div class="row between bar"><span class="small">{{ [`${at! + 1} / ${photos.length}`, dateTime(shown.at), shown.by].filter(Boolean).join(' · ') }}</span>
        <span class="tools"><button v-if="photos.length > 1" class="btn bare" :aria-label="t('prev')" @click="turn(-1)"><Icon name="back" /></button><button v-if="photos.length > 1" class="btn bare" :aria-label="t('next')" @click="turn(1)"><Icon name="next" /></button><button v-if="shown.removable" class="btn bare" :disabled="busy" @click="drop(shown)">{{ t('delete') }}</button><button class="btn bare" :aria-label="t('close')" @click="at = null"><Icon name="close" /></button></span></div></template></dialog>
  </div>
</template>
<style scoped>
.sr { position: absolute; width: 1px; height: 1px; opacity: 0; } .busy { opacity: .5; }
.shoot { margin-bottom: 16px; } .none { padding: 4px 0 8px; } .last { margin-bottom: 14px; flex-wrap: nowrap; } .last .btn { flex: none; }
.shots { display: grid; grid-template-columns: repeat(auto-fill, minmax(130px, 1fr)); gap: 8px; }
.shots button { aspect-ratio: 3 / 4; padding: 0; border: 0; border-radius: var(--r-s); overflow: hidden; background: var(--sunken); } .shots img { width: 100%; height: 100%; object-fit: cover; display: block; }
.sizes { display: grid; grid-template-columns: repeat(auto-fill, minmax(130px, 1fr)); gap: 14px; } .wide { grid-column: 1 / -1; }
.kv { max-width: 520px; }
.viewer { width: 100vw; height: 100dvh; max-width: none; max-height: none; margin: 0; padding: 0; border: 0; border-radius: 0; background: #111; color: #fff; } .viewer[open] { display: flex; flex-direction: column; }
.viewer img { flex: 1; min-height: 0; width: 100%; object-fit: contain; } .bar { flex-wrap: nowrap; padding: 8px 14px; } .bar .btn { color: #fff; } .tools { display: flex; flex: none; } .tools .btn { padding-inline: 10px; }
@media (pointer: fine) { .camera { display: none; } }
@media (max-width: 700px) { .shoot .btn { flex: 1; } .shots { grid-template-columns: repeat(3, 1fr); } .sizes { grid-template-columns: 1fr 1fr; } }
</style>

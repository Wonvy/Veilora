<script setup lang="ts">
/** Chooses a picture, moves and enlarges it inside a square, and sends only that square, small. */
import { onUnmounted, reactive, ref } from 'vue'
import { api } from '../api'
import { t } from '../i18n'
import { boot, toast, useAction } from '../store'
import Face from './Face.vue'
import Modal from './Modal.vue'
const props = defineProps<{ id: number; name: string; /** Whose picture: one's own, or that of the account being edited. */ url: string; has: boolean }>()
const BOX = 260, SIZE = 256
const img = ref<HTMLImageElement>(), src = ref('')
const c = reactive({ w: 0, h: 0, zoom: 1, x: 0, y: 0 })
const { busy, run } = useAction()
/** The picture always covers the square. */
const scale = () => (BOX / Math.min(c.w, c.h)) * c.zoom
function hold() {
  const k = scale(), mx = Math.max(0, (c.w * k - BOX) / 2), my = Math.max(0, (c.h * k - BOX) / 2)
  c.x = Math.max(-mx, Math.min(mx, c.x)); c.y = Math.max(-my, Math.min(my, c.y))
}
const close = () => { URL.revokeObjectURL(src.value); src.value = '' }
onUnmounted(close)
function choose(e: Event) {
  const input = e.target as HTMLInputElement, file = input.files?.[0]
  input.value = ''
  if (!file) return
  const url = URL.createObjectURL(file), probe = new Image()
  probe.onload = () => { Object.assign(c, { w: probe.naturalWidth, h: probe.naturalHeight, zoom: 1, x: 0, y: 0 }); src.value = url }
  probe.onerror = () => { URL.revokeObjectURL(url); toast(t('err.bad_image'), true) }
  probe.src = url
}
const down = (e: PointerEvent) => (e.currentTarget as Element).setPointerCapture(e.pointerId)
const move = (e: PointerEvent) => { if ((e.currentTarget as Element).hasPointerCapture(e.pointerId)) { c.x += e.movementX; c.y += e.movementY; hold() } }
const zoom = (v: number) => { const z = Math.max(1, Math.min(4, v)); c.x *= z / c.zoom; c.y *= z / c.zoom; c.zoom = z; hold() }
const save = async () => {
  const done = await run(async () => {
    const out = document.createElement('canvas'), k = scale(), part = BOX / k
    out.width = out.height = SIZE
    const g = out.getContext('2d')!
    g.fillStyle = '#fff'; g.fillRect(0, 0, SIZE, SIZE); g.imageSmoothingQuality = 'high'
    g.drawImage(img.value!, c.w / 2 - c.x / k - part / 2, c.h / 2 - c.y / k - part / 2, part, part, 0, 0, SIZE, SIZE)
    const blob = await new Promise<Blob>((ok, no) => out.toBlob((b) => (b ? ok(b) : no()), 'image/jpeg', 0.85))
    await api('PUT', props.url, blob); await boot()
  }, t('saved'))
  if (done) close()
}
const drop = () => run(async () => { await api('DELETE', props.url); await boot() })
</script>
<template>
  <div class="row"><Face :id="id" :name="name" :size="64" />
    <label class="btn">{{ t(has ? 'avatar.change' : 'avatar.add') }}<input type="file" accept="image/*" class="sr" @change="choose" /></label>
    <button v-if="has" type="button" class="btn bare" :disabled="busy" @click="drop">{{ t('remove') }}</button></div>
  <Modal v-if="src" slim :title="t('avatar.crop')" @close="close">
    <div class="box" @pointerdown.prevent="down" @pointermove="move" @wheel.prevent="zoom(c.zoom * ($event.deltaY < 0 ? 1.08 : 0.93))"><img ref="img" :src="src" alt="" draggable="false" :style="{ width: `${c.w * scale()}px`, height: `${c.h * scale()}px`, translate: `calc(-50% + ${c.x}px) calc(-50% + ${c.y}px)` }" /></div>
    <label class="zoom"><span class="small muted">{{ t('avatar.zoom') }}</span><input type="range" min="1" max="4" step="0.01" :value="c.zoom" @input="zoom(+($event.target as HTMLInputElement).value)" /></label>
    <template #footer><button type="button" class="btn main" :disabled="busy" @click="save">{{ t('save') }}</button></template></Modal>
</template>
<style scoped>
.sr { position: absolute; width: 1px; height: 1px; opacity: 0; } .btn:focus-within { outline: 2px solid var(--accent); outline-offset: 2px; }
.box { position: relative; width: 260px; height: 260px; margin: 0 auto; overflow: hidden; border-radius: 50%; background: var(--sunken); cursor: grab; touch-action: none; }
.box:active { cursor: grabbing; } .box img { position: absolute; left: 50%; top: 50%; max-width: none; pointer-events: none; }
.zoom { display: flex; align-items: center; gap: 12px; margin-top: 18px; } .zoom input { flex: 1; min-height: 32px; accent-color: var(--fill); }
</style>

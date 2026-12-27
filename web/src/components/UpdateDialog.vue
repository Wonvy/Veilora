<script setup lang="ts">
import { computed } from 'vue'
import { ApiError } from '../api'
import { errorText, t } from '../i18n'
import { useAction } from '../store'
import { installUpdate, skipUpdate, update } from '../update'
import Modal from './Modal.vue'
const { busy, run } = useAction()
const d = computed(() => update.data)
const close = () => (update.open = false)
const skip = async () => { if (await run(skipUpdate, t('update.skipped', { version: d.value.found.version }))) close() }
const lines = computed(() => String(d.value.found.notes).split('\n').filter((x) => x.trim()).map((x) => (x.startsWith('- ') ? { li: true, text: x.slice(2) } : { li: false, text: x })))
const direct = computed(() => d.value.can_install && d.value.error !== 'update_needs_installer')
</script>
<template>
  <Modal :title="t('update.found', { version: d.found.version })" @close="close">
    <div class="stack">
      <p class="small muted">{{ t('update.current', { version: d.version }) }}</p>
      <div v-if="lines.length" class="notes"><p v-for="(x, i) in lines" :key="i" :class="{ li: x.li }">{{ x.text }}</p></div>
      <p v-if="d.error" class="note bad">{{ errorText(new ApiError(d.error)) }}</p>
      <p v-if="d.state === 'downloading'" class="note" role="status">{{ t('update.downloading', { n: d.progress }) }}</p>
      <p v-else-if="d.state === 'installing'" class="note" role="status">{{ t('update.installing') }}</p>
      <p v-else class="small muted">{{ t(direct ? 'update.ask' : 'update.manual_note') }}</p>
    </div>
    <template v-if="d.state === 'idle'" #footer>
      <button v-if="!d.skipped" class="btn bare skip" :disabled="busy" @click="skip">{{ t('update.skip') }}</button>
      <button class="btn" @click="close">{{ t('update.later') }}</button>
      <button v-if="direct" class="btn main" :disabled="busy" @click="run(installUpdate)">{{ t('update.install') }}</button>
      <a v-else-if="d.page" class="btn main" :href="d.page" target="_blank" rel="noopener">{{ t('update.manual') }}</a>
    </template>
  </Modal>
</template>
<style scoped>
.notes { display: grid; gap: 8px; overflow-wrap: anywhere; }
.li { position: relative; padding-left: 16px; }
.li::before { content: ''; position: absolute; left: 3px; top: .65em; width: 5px; height: 5px; border-radius: 50%; background: var(--fill); }
.skip { margin-right: auto; margin-left: -8px; }
</style>

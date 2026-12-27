<script setup lang="ts">
import { onUnmounted, ref } from 'vue'
import { t } from '../i18n'
import { copyImage, draw, type Slip } from '../slip'
import { app, toast } from '../store'
import Icon from './Icon.vue'
import Modal from './Modal.vue'
const props = defineProps<{ slip: Slip }>()
/** Where the clipboard is out of reach, as on phones in the shop, the picture is shown to be saved by hand. */
const shown = ref('')
const close = () => { URL.revokeObjectURL(shown.value); shown.value = '' }
onUnmounted(close)
async function copy() {
  const image = draw(props.slip, app.branding.name)
  if (await copyImage(image)) toast(t('slip.copied'))
  else shown.value = URL.createObjectURL(await image)
}
</script>
<template><button type="button" class="btn" @click="copy"><Icon name="copy" />{{ t('slip.copy') }}</button>
  <Modal v-if="shown" :title="t('slip.copy')" @close="close"><p class="small muted">{{ t('slip.save_note') }}</p><img :src="shown" :alt="slip.title" />
    <template #footer><a class="btn main" :href="shown" :download="`${slip.title}.png`">{{ t('slip.save') }}</a></template></Modal></template>
<style scoped>img { display: block; max-width: 100%; margin-top: 12px; border: 1px solid var(--line); -webkit-touch-callout: default; }</style>

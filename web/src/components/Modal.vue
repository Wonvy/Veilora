<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { t } from '../i18n'
import Icon from './Icon.vue'
defineProps<{ title: string; slim?: boolean }>()
const emit = defineEmits<{ close: [] }>()
const el = ref<HTMLDialogElement>()
onMounted(() => el.value!.showModal())
</script>
<template>
  <dialog ref="el" :class="{ slim }" :aria-label="title" @cancel.prevent="emit('close')">
    <header><h2>{{ title }}</h2><button type="button" class="btn bare" :aria-label="t('close')" @click="emit('close')"><Icon name="close" /></button></header>
    <div class="body"><slot /></div>
    <footer v-if="$slots.footer"><slot name="footer" /></footer>
  </dialog>
</template>

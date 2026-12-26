<script setup lang="ts">
import QR from 'qrcode'
import { ref, watchEffect } from 'vue'
const props = defineProps<{ url: string }>()
const src = ref('')
watchEffect(async () => (src.value = await QR.toDataURL(props.url, { width: 440, margin: 2 })))
</script>
<template><figure><img v-if="src" :src="src" :alt="url" width="190" height="190" /><figcaption><a :href="url" target="_blank" rel="noopener">{{ url }}</a></figcaption></figure></template>
<style scoped>figure { margin: 0; text-align: center; } img { border-radius: 8px; display: block; margin: 0 auto 8px; } a { overflow-wrap: anywhere; }</style>

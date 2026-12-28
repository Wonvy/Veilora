<script setup lang="ts">
/** The picture of someone on the staff, or the first letter of the name. */
import { computed } from 'vue'
import { app } from '../store'
const props = defineProps<{ id?: number | null; name?: string | null; size?: number }>()
const at = computed(() => (props.id ? app.avatars[props.id] : undefined))
</script>
<template><span class="face" :style="{ '--d': `${size ?? 28}px` }" :title="name ?? undefined" aria-hidden="true"><img v-if="at" :src="`/api/avatars/${id}?v=${encodeURIComponent(at)}`" alt="" /><template v-else>{{ [...(name || '?')][0] }}</template></span></template>
<style scoped>
.face { flex: none; display: inline-grid; place-items: center; width: var(--d); height: var(--d); border-radius: 50%; overflow: hidden; background: var(--fill); color: var(--on-fill); font-size: calc(var(--d) * .42); line-height: 1; font-weight: 600; vertical-align: middle; }
img { width: 100%; height: 100%; object-fit: cover; }
</style>

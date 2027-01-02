<script setup lang="ts">
/** Two or three ways to look at the same thing. */
defineProps<{ modelValue: string; options: { value: string; label: string }[]; name: string }>()
const emit = defineEmits<{ 'update:modelValue': [v: string] }>()
</script>
<template><span class="switch" role="group" :aria-label="name"><button v-for="x in options" :key="x.value" type="button" :class="{ on: x.value === modelValue }" :aria-pressed="x.value === modelValue" @click="emit('update:modelValue', x.value)">{{ x.label }}</button></span></template>
<style scoped>
.switch { display: inline-flex; flex: none; padding: 2px; border-radius: var(--r); background: var(--sunken); }
button { min-height: 26px; padding: 2px 10px; border: 0; border-radius: var(--r-s); background: none; color: var(--muted); font-size: 12px; white-space: nowrap; transition: background .15s, color .15s; }
button:hover { color: var(--ink); } .on { background: var(--surface); box-shadow: 0 0 0 1px var(--line); color: var(--ink); }
[data-touch] button { min-height: 40px; padding: 4px 14px; font-size: 14px; }
</style>

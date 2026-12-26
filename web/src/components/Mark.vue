<script setup lang="ts">
import { computed } from 'vue'
import { matchAt } from '../search'
/** Text with the searched part marked. `span` is where the server found a pinyin match. */
const props = defineProps<{ text: string | null | undefined; q: unknown; span?: [number, number] }>()
const at = computed(() => matchAt(props.text ?? '', String(props.q ?? '')) ?? props.span)
</script>
<template><span><template v-if="at">{{ text!.slice(0, at[0]) }}<mark>{{ text!.slice(...at) }}</mark>{{ text!.slice(at[1]) }}</template><template v-else>{{ text }}</template></span></template>

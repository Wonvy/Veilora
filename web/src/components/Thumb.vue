<script setup lang="ts">
import Icon from './Icon.vue'
defineProps<{ id: number | null | undefined }>()
</script>
<template><img v-if="id" class="thumb" :src="`/api/photos/${id}`" alt="" loading="lazy" /><span v-else class="thumb"><Icon name="dress" /></span></template>

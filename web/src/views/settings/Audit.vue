<script setup lang="ts">
import { get } from '../../api'
import { dateTime, t } from '../../i18n'
import { useLoad } from '../../store'
const { data, error } = useLoad(() => get('/api/audit'))
</script>
<template>
  <p v-if="error" class="note bad">{{ error }}</p><p class="muted small">{{ t('audit.note') }}</p>
  <section class="panel"><ul class="list"><li v-for="a in data" :key="a.id" class="item"><span class="grow">{{ a.user_name ?? '—' }} · {{ t(`audit.${a.action}`) }}<template v-if="a.target"> · {{ a.target }}</template></span><span class="small muted num">{{ dateTime(a.created_at) }}</span></li></ul></section>
</template>

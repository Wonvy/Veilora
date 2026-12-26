<script setup lang="ts">
import { inject } from 'vue'
import { get } from '../api'
import Chips from '../components/Chips.vue'
import { appointment, date, dayLabel, t } from '../i18n'
import { useLoad } from '../store'
const { data, error } = useLoad(() => get('/api/home'))
const add = inject<() => void>('add')!
</script>
<template>
  <div class="page">
    <h1>{{ data ? dayLabel(data.today) : '\u00a0' }}</h1>
    <p v-if="error" class="note bad">{{ error }}</p>
    <div v-if="data" class="cols">
      <div class="stack">
      <section v-if="data.tasks.length" class="panel"><header><h2>{{ t('home.tasks') }}</h2></header>
        <ul class="list"><li v-for="e in data.tasks" :key="e.type + e.id + e.time"><RouterLink class="item" :to="e.is_order ? `/orders/${e.id}` : `/customers/${e.id}`"><span class="chip" :class="`e-${e.type}`">{{ appointment(e) }}</span><b class="grow">{{ e.name }}</b>
          <span class="small num" :class="e.date < data.today ? 'bad' : 'muted'">{{ e.date < data.today ? t('home.overdue', { date: date(e.date) }) : e.date > data.today ? t('tomorrow') : e.time || t('today') }}</span></RouterLink></li></ul></section>
      <section class="panel">
        <header><h2>{{ t('home.due') }}</h2><RouterLink v-if="data.due.length" to="/customers?due=1&sort=follow" class="small">{{ t('home.all') }}</RouterLink></header>
        <ul class="list">
          <li v-for="c in data.due" :key="c.id"><RouterLink class="item" :to="`/customers/${c.id}`"><span class="grow"><b>{{ c.name }}</b><br /><Chips :stage="c.stage" :category="c.category_id" /></span>
            <span class="small num" :class="c.next_follow_at < data.today ? 'bad' : 'muted'">{{ c.next_follow_at < data.today ? t('home.overdue', { date: date(c.next_follow_at) }) : t('today') }}</span></RouterLink></li>
        </ul>
        <p v-if="!data.due.length" class="empty">{{ t('home.no_due') }}</p>
      </section>
      </div>
      <div class="stack">
        <section class="panel">
          <header><h2>{{ t('home.weddings') }}</h2></header>
          <ul class="list"><li v-for="c in data.weddings" :key="c.id"><RouterLink class="item" :to="`/customers/${c.id}`"><b class="grow">{{ c.name }}</b><span class="small muted num">{{ date(c.wedding_date) }}</span></RouterLink></li></ul>
          <p v-if="!data.weddings.length" class="empty">{{ t('home.no_weddings') }}</p>
        </section>
        <section class="panel">
          <header><h2>{{ t('home.recent') }}</h2></header>
          <ul class="list"><li v-for="c in data.recent" :key="c.id"><RouterLink class="item" :to="`/customers/${c.id}`"><b class="grow">{{ c.name }}</b><Chips :stage="c.stage" /></RouterLink></li></ul>
          <div v-if="!data.recent.length" class="empty stack"><p>{{ t('customers.none') }}</p><p><button class="btn main" @click="add">{{ t('customer.add') }}</button></p></div>
        </section>
      </div>
    </div>
  </div>
</template>
<style scoped>
.cols { display: grid; grid-template-columns: 3fr 2fr; gap: 40px 64px; align-items: start; }
@media (max-width: 900px) { .cols { grid-template-columns: minmax(0, 1fr); } }
</style>

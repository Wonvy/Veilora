<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { get } from '../api'
import Chips from '../components/Chips.vue'
import Mark from '../components/Mark.vue'
import { date, t } from '../i18n'
import { matchAt } from '../search'
import { app, isManager, sourceName, STAGES, useLoad } from '../store'
const route = useRoute(), router = useRouter()
const qs = () => new URLSearchParams(Object.entries(route.query).filter(([, v]) => v) as [string, string][])
const { data, error, load } = useLoad(() => get(`/api/customers?${qs()}`))
watch(() => route.query, () => route.path === '/customers' && load())
const set = (k: string, v: string) => router.replace({ query: { ...route.query, [k]: v || undefined, ...(k !== 'page' && { page: undefined }) } })
const val = (k: string) => String(route.query[k] ?? '')
/** Matches in fields the list does not normally show, so it is clear why a client was found. */
const also = (c: any) => [['f.partner_name', c.partner_name, c.partner_span], ['f.wechat', c.wechat]].filter(([, v, span]) => v && val('q') && (span || matchAt(v, val('q')))) as [string, string, [number, number]?][]
const tags = computed(() => val('tags').split(',').filter(Boolean))
const toggleTag = (id: number) => { const s = String(id); set('tags', (tags.value.includes(s) ? tags.value.filter((x) => x !== s) : [...tags.value, s]).join(',')) }
const filters = ['stage', 'source', 'category', 'tags', 'owner', 'due', 'deleted']
const count = computed(() => filters.filter((k) => val(k)).length)
const open = ref(false)
const clear = () => router.replace({ query: { q: val('q') || undefined } })
const pages = computed(() => Math.max(1, Math.ceil((data.value?.total ?? 0) / (data.value?.size ?? 30))))
const pick = (e: Event) => (e.target as HTMLSelectElement).value
</script>
<template>
  <div class="page">
    <div class="row between"><h1>{{ t(val('deleted') ? 'customers.deleted' : 'nav.people') }} <span v-if="data" class="muted num total">{{ data.total }}</span></h1>
      <button class="btn fold-btn" :aria-expanded="open" @click="open = !open">{{ t('filter') }}<b v-if="count" class="num">{{ count }}</b></button></div>
    <div class="filters" :class="{ open }">
      <select :value="val('stage')" :aria-label="t('f.stage')" @change="set('stage', pick($event))"><option value="">{{ t('f.stage') }}</option><option v-for="s in STAGES" :key="s" :value="s">{{ t(`stage.${s}`) }}</option></select>
      <select :value="val('source')" :aria-label="t('f.source_id')" @change="set('source', pick($event))"><option value="">{{ t('f.source_id') }}</option><option v-for="s in app.sources" :key="s.id" :value="s.id">{{ sourceName(s) }}</option></select>
      <select :value="val('category')" :aria-label="t('f.category')" @change="set('category', pick($event))"><option value="">{{ t('f.category') }}</option><option v-for="l in app.labels.filter((l) => l.kind === 'category')" :key="l.id" :value="l.id">{{ l.name }}</option></select>
      <select v-if="isManager()" :value="val('owner')" :aria-label="t('f.owner_id')" @change="set('owner', pick($event))"><option value="">{{ t('f.owner_id') }}</option><option value="none">{{ t('unassigned') }}</option><option v-for="u in app.users" :key="u.id" :value="u.id">{{ u.name }}</option></select>
      <select :value="val('sort') || 'recent'" :aria-label="t('sort')" @change="set('sort', pick($event))"><option v-for="s in ['recent', 'follow', 'wedding', 'referrals']" :key="s" :value="s">{{ t(`sort.${s}`) }}</option></select>
      <label class="check"><input type="checkbox" :checked="!!val('due')" @change="set('due', val('due') ? '' : '1')" />{{ t('home.due') }}</label>
      <label v-if="isManager()" class="check"><input type="checkbox" :checked="!!val('deleted')" @change="set('deleted', val('deleted') ? '' : '1')" />{{ t('customers.deleted') }}</label>
      <button v-for="l in app.labels.filter((l) => l.kind === 'tag')" :key="l.id" class="tag" :class="{ on: tags.includes(String(l.id)) }" :aria-pressed="tags.includes(String(l.id))" @click="toggleTag(l.id)"><span class="chip" :class="`c-${l.color}`">#{{ l.name }}</span></button>
      <button v-if="count" class="btn bare" @click="clear">{{ t('filter.clear') }}</button>
    </div>
    <p v-if="error" class="note bad">{{ error }}</p>
    <section v-if="data?.items.length" class="panel">
      <div class="desk scroll"><table>
        <thead><tr><th>{{ t('f.name') }}</th><th>{{ t('f.phone') }}</th><th>{{ t('f.source_id') }}</th><th>{{ t('f.wedding_date') }}</th><th>{{ t('f.next_follow_at') }}</th><th v-if="isManager()">{{ t('f.owner_id') }}</th></tr></thead>
        <tbody><tr v-for="c in data.items" :key="c.id" @click="router.push(`/customers/${c.id}`)">
          <td><RouterLink :to="`/customers/${c.id}`" class="name" @click.stop><Mark :text="c.name" :q="val('q')" :span="c.span" /></RouterLink> <span v-if="c.referral_count" class="small muted">{{ t('customers.introduced', { n: c.referral_count }) }}</span><br /><Chips :stage="c.stage" :category="c.category_id" :tags="c.tag_ids" /><div v-for="[k, v, s] in also(c)" :key="k" class="small muted">{{ t(k) }} <Mark :text="v" :q="val('q')" :span="s" /></div></td>
          <td class="num"><Mark :text="c.phone" :q="val('q')" /></td>
          <td>{{ c.source_name ? sourceName({ code: c.source_code, name: c.source_name }) : '' }}<div v-if="c.referrer_name" class="small muted">{{ c.referrer_name }}</div></td>
          <td class="num">{{ date(c.wedding_date) }}</td><td class="num">{{ date(c.next_follow_at) }}</td><td v-if="isManager()">{{ c.owner_name }}</td></tr></tbody>
      </table></div>
      <ul class="list phone"><li v-for="c in data.items" :key="c.id"><RouterLink class="item" :to="`/customers/${c.id}`">
        <span class="grow"><span class="row between"><b><Mark :text="c.name" :q="val('q')" :span="c.span" /></b><span class="small muted num"><Mark :text="c.phone" :q="val('q')" /></span></span><Chips :stage="c.stage" :category="c.category_id" :tags="c.tag_ids" />
          <span v-for="[k, v, s] in also(c)" :key="k" class="small muted line">{{ t(k) }} <Mark :text="v" :q="val('q')" :span="s" /></span>
          <span class="small muted line"><template v-if="c.wedding_date">{{ t('f.wedding_date') }} {{ date(c.wedding_date) }}</template><template v-if="c.referrer_name"> · {{ t('customers.by', { name: c.referrer_name }) }}</template></span></span></RouterLink></li></ul>
    </section>
    <p v-else-if="data" class="panel empty">{{ t(val('q') || count ? 'customers.no_match' : 'customers.none') }}</p>
    <div v-if="pages > 1" class="row pager"><button class="btn" :disabled="data!.page <= 1" @click="set('page', String(data!.page - 1))">{{ t('prev') }}</button><span class="num">{{ data!.page }} / {{ pages }}</span><button class="btn" :disabled="data!.page >= pages" @click="set('page', String(data!.page + 1))">{{ t('next') }}</button></div>
  </div>
</template>
<style scoped>
.total { font-weight: 400; font-size: 16px; }
.filters { display: flex; flex-wrap: wrap; gap: 8px 10px; align-items: center; }
.filters select { width: auto; max-width: 170px; }
.tag { border: 0; border-radius: var(--r); padding: 3px; background: none; }
.tag.on { background: var(--sunken); } .tag.on .chip { color: var(--ink); font-weight: 600; }
.fold-btn, .phone { display: none; }
tbody tr { cursor: pointer; }
@media (hover: hover) { tbody tr:hover { background: var(--sunken); } }
.name { font-weight: 600; color: var(--ink); }
.line { display: block; }
td:not(:first-child), th { white-space: nowrap; }
.filters .check { align-items: center; } .filters .check input { margin: 0; }
.pager { justify-content: center; }
/* The table is too wide for an upright tablet. */
@media (max-width: 1100px) { [data-touch] .desk { display: none; } [data-touch] .phone { display: block; } }
@media (max-width: 760px) {
  .desk { display: none; } .phone { display: block; } .fold-btn { display: inline-flex; }
  .filters { display: none; } .filters.open { display: flex; }
  .filters select { width: calc(50% - 11px); max-width: none; }
}
</style>

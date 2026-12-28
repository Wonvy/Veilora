<script setup lang="ts">
import { computed, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { get } from '../api'
import { looks, useBoard } from '../board'
import Bars from '../components/Bars.vue'
import Icon from '../components/Icon.vue'
import Columns from '../components/Columns.vue'
import Pie from '../components/Pie.vue'
import Switch from '../components/Switch.vue'
import { t, yearLabel } from '../i18n'
import { app, may, sourceName, STAGES, useLoad } from '../store'
const route = useRoute(), router = useRouter()
const everyone = computed(() => may('customers.all'))
const { data, error, load } = useLoad(() => get(`/api/board?year=${encodeURIComponent(String(route.query.year ?? ''))}`))
watch(() => route.query.year, () => route.path === '/board' && load())

const { year, last, thisYear, years, added, yearly, earned, weddings, fresh, tiles, stages, sources, staff, plain, compact } = useBoard(data)
const overTime = () => [{ value: 'bars', label: t('board.as_columns') }, { value: 'line', label: t('board.as_line') }]
const ofWhole = () => [{ value: 'bars', label: t('board.as_bars') }, { value: 'pie', label: t('board.as_pie') }]
const pick = (y: string) => router.replace({ query: { year: y === thisYear.value ? undefined : y } })
</script>
<template>
  <div class="page">
    <div class="row between"><h1>{{ t('nav.board') }}</h1>
      <RouterLink v-if="data" class="btn print" :to="{ path: '/print', query: { board: year } }"><Icon name="print" />{{ t('print.do') }}</RouterLink>
      <div v-if="data" class="years" role="group" :aria-label="t('board.year')"><button v-for="y in [...years].reverse()" :key="y" class="btn tab num" :class="{ on: y === year }" :aria-pressed="y === year" @click="pick(y)">{{ yearLabel(`${y}-01-01`) }}</button></div></div>
    <p v-if="error" class="note bad">{{ error }}</p>
    <template v-if="data">
      <div class="tiles"><RouterLink v-for="x in tiles" :key="x.name" :to="x.to" class="tile"><span class="small muted">{{ x.name }}</span><b class="num">{{ x.value }}</b><span class="small muted num">{{ x.note || '\u00a0' }}</span></RouterLink></div>
      <p class="small muted hint">{{ t(everyone ? 'board.hint' : 'board.hint_mine') }}</p>
      <div class="pair">
        <section class="panel"><header><h2>{{ t('board.monthly') }}</h2><span class="key small muted num"><i />{{ year }}<i class="was" />{{ last }}</span><Switch v-model="looks.added" :options="overTime()" :name="t('board.look')" /></header><Columns :items="added" :line="looks.added === 'line'" :show="plain" :name="t('board.monthly')" /></section>
        <section class="panel"><header><h2>{{ t('board.yearly') }}</h2></header><div class="long"><Columns :items="yearly" :show="plain" :name="t('board.yearly')" :style="{ minWidth: `${years.length * 44}px` }" /></div></section>
      </div>
      <div class="even">
        <section class="panel"><header><h2>{{ t('board.sources') }}</h2><Switch v-model="looks.sources" class="push" :options="ofWhole()" :name="t('board.look')" /><RouterLink v-if="may('partners') && app.partners.length" to="/shops" class="small">{{ t('nav.shops') }}</RouterLink><span v-else class="small muted num">{{ year }}</span></header><Pie v-if="sources.length && looks.sources === 'pie'" :items="sources" :name="t('board.sources')" :unit="t('board.new')" /><Bars v-else-if="sources.length" :items="sources" :name="t('board.sources')" /><p v-else class="empty">{{ t('board.none') }}</p></section>
        <section class="panel"><header><h2>{{ t('board.stages') }}</h2><span class="small muted num">{{ year }}</span></header><Bars v-if="fresh" :items="stages" :name="t('board.stages')" /><p v-else class="empty">{{ t('board.none') }}</p></section>
      </div>
      <section class="panel"><header><h2>{{ t('board.money') }}</h2><span class="key small muted num"><i />{{ year }}<i class="was" />{{ last }}</span><Switch v-model="looks.money" :options="overTime()" :name="t('board.look')" /></header><Columns :items="earned" :line="looks.money === 'line'" :show="compact" :name="t('board.money')" /></section>
      <div :class="{ even: everyone }">
        <section class="panel"><header><h2>{{ t('board.weddings') }}</h2></header><Columns :items="weddings" :show="plain" :name="t('board.weddings')" /></section>
        <section v-if="everyone" class="panel"><header><h2>{{ t('board.staff') }}</h2><span class="small muted num">{{ year }}</span></header><Bars v-if="staff.length" :items="staff" :name="t('board.staff')" /><p v-else class="empty">{{ t('board.none') }}</p></section>
      </div>
    </template>
  </div>
</template>
<style scoped>
.page { gap: 40px; } .print { margin: 0 auto 0 14px; }
.years { display: flex; overflow-x: auto; scrollbar-width: none; max-width: 100%; } .years .btn { flex: none; margin: 0 0 0 16px; }
.tiles { display: grid; grid-template-columns: 1fr 1fr 1fr 1.6fr; gap: 12px 24px; margin: 0 -14px; }
.tile { display: grid; align-content: start; gap: 2px; padding: 10px 14px; border-radius: var(--r); color: inherit; transition: background .15s, box-shadow .15s; }
.tile b { font: 600 32px/1.25 var(--display); }
.tile:active { background: var(--sunken); }
@media (hover: hover) { .tile:hover { background: var(--hi); box-shadow: var(--rest); text-decoration: none; } }
.hint { margin-top: -26px; }
.pair { display: grid; grid-template-columns: 5fr 2fr; gap: 40px 48px; } .even { display: grid; grid-template-columns: 1fr 1fr; gap: 40px 48px; }
.pair > *, .even > * { min-width: 0; }
.panel > header { flex-wrap: wrap; margin-bottom: 12px; } .panel h2 { white-space: nowrap; }
.push { margin-left: auto; } .panel > header:has(.key) .key { margin-left: auto; }
.key { display: inline-flex; align-items: center; gap: 6px; } .key i { width: 10px; height: 10px; border-radius: 3px; background: var(--accent); } .key .was { margin-left: 8px; background: color-mix(in oklab, var(--accent) 32%, var(--bg)); }
@media (max-width: 900px) { .pair, .even { grid-template-columns: minmax(0, 1fr); } .tiles { grid-template-columns: 1fr 1fr; } }
@media (max-width: 760px) { .years .btn { margin: 0 16px 0 0; } .tile b { font-size: 26px; } .panel > header { padding-bottom: 6px; } }
</style>

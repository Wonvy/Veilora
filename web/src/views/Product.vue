<script setup lang="ts">
import { computed, inject, reactive, ref } from 'vue'
import { useRoute } from 'vue-router'
import { api, get, post } from '../api'
import Icon from '../components/Icon.vue'
import Modal from '../components/Modal.vue'
import ProductForm from '../components/ProductForm.vue'
import { isoDay, money, shift, shrink } from '../goods'
import { date, dateTime, monthLabel, t, weekday } from '../i18n'
import { ask, isManager, toast, useAction, useLoad } from '../store'
const url = `/api/products/${useRoute().params.id}`
const { data: p, error, load } = useLoad(() => get(url))
const { busy, run } = useAction()
const newOrder = inject<(p?: any) => void>('order')!
const editing = ref(false), adjusting = ref(false), at = ref(0)
const adj = reactive({ delta: 1, note: '' })
const adjust = async () => { if (await run(() => post(`${url}/stock`, adj), t('saved'))) { adjusting.value = false; load() } }
async function upload(e: Event) {
  const input = e.target as HTMLInputElement, files = [...(input.files ?? [])]
  input.value = ''
  await run(async () => { for (const f of files) { const img = await shrink(f).catch(() => null); if (!img) { toast(t('err.bad_image'), true); continue } await post(`${url}/photos`, img) } })
  load()
}
const cover = (id: number) => run(() => post(`/api/photos/${id}/cover`), t('saved')).then(() => { at.value = 0; load() })
async function drop(id: number) { if (await ask(t('product.photo_ask'), t('delete'), true) && (await run(() => api('DELETE', `/api/photos/${id}`)))) { at.value = 0; load() } }

const month = ref(isoDay().slice(0, 7))
const move = (n: number) => { const [y, m] = month.value.split('-').map(Number); month.value = isoDay(new Date(y, m - 1 + n, 1)).slice(0, 7) }
const days = computed(() => { const [y, m] = month.value.split('-').map(Number); const lead = (new Date(y, m - 1, 1).getDay() + 6) % 7; const len = Math.ceil((lead + new Date(y, m, 0).getDate()) / 7) * 7; return Array.from({ length: len }, (_, i) => shift(`${month.value}-01`, i - lead)) })
const used = (d: string) => p.value.bookings.reduce((n: number, b: any) => (b.block_from <= d && b.block_to >= d ? n + b.qty : n), 0)
/** Days with the customer versus buffer days before and after. */
const buffer = (d: string) => used(d) && !p.value.bookings.some((b: any) => b.pickup_date <= d && b.return_date >= d)
</script>
<template>
  <div class="page">
    <p v-if="error" class="note bad">{{ error }}</p>
    <template v-if="p">
      <div class="row between"><div><h1>{{ p.name }} <span v-if="p.kind === 'single' && !p.qty" class="chip c-gray">{{ t('pstate.sold') }}</span><span v-else-if="p.state !== 'active'" class="chip c-amber">{{ t(`pstate.${p.state}`) }}</span></h1><p class="muted small">{{ [t(`ptype.${p.type}`), p.code, p.size, p.color].filter(Boolean).join(' · ') }}</p></div>
        <div class="row"><button v-if="p.qty && p.state !== 'retired'" class="btn main" @click="newOrder({ product: { ...p, photo: p.photos[0] } })">{{ t('order.add') }}</button><button v-if="isManager()" class="btn" @click="editing = true">{{ t('edit') }}</button></div></div>
      <div class="split">
        <section class="panel pad stack"><div class="row between"><h2>{{ monthLabel(`${month}-01`) }}</h2><div class="row"><button class="btn" :aria-label="t('prev')" @click="move(-1)"><Icon name="back" /></button><button class="btn" :aria-label="t('next')" @click="move(1)"><Icon name="next" /></button></div></div>
          <div class="cal"><span v-for="d in days.slice(0, 7)" :key="d" class="small muted">{{ weekday(d) }}</span>
            <span v-for="d in days" :key="d" class="day num" :class="{ out: !d.startsWith(month), full: used(d) >= p.qty && used(d), part: used(d) && used(d) < p.qty, buf: buffer(d), today: d === isoDay() }" :title="used(d) ? t('product.used', { n: used(d), total: p.qty }) : ''">{{ +d.slice(8) }}<small v-if="p.kind === 'stock' && used(d)">{{ used(d) }}/{{ p.qty }}</small></span></div>
          <p class="row small muted"><span class="key full" />{{ t('product.busy') }}<span class="key full buf" />{{ t('product.buffer') }}<template v-if="p.kind === 'stock'"><span class="key part" />{{ t('product.partly') }}</template></p>
          <ul class="list"><li v-for="(b, i) in p.bookings" :key="i" class="book"><span class="grow num">{{ date(b.pickup_date) }} → {{ date(b.return_date) }}<template v-if="b.qty > 1"> × {{ b.qty }}</template></span><RouterLink v-if="b.order_id" :to="`/orders/${b.order_id}`">{{ b.name }}</RouterLink><span v-else class="muted">{{ t('graph.closed') }}</span><span class="small muted">{{ t(`istate.${b.status}`) }}</span></li></ul>
          <p v-if="!p.bookings.length" class="muted">{{ t('product.no_bookings') }}</p></section>
        <div class="stack">
          <section class="panel pad stack"><img v-if="p.photos.length" class="big" :src="`/api/photos/${p.photos[at] ?? p.photos[0]}?size=full`" :alt="p.name" /><p v-else class="muted">{{ t('product.no_photos') }}</p>
            <div v-if="p.photos.length > 1" class="row"><button v-for="(id, i) in (p.photos as number[])" :key="id" class="pick" :class="{ on: i === at }" :aria-label="String(i + 1)" @click="at = i"><img class="thumb" :src="`/api/photos/${id}`" alt="" /></button></div>
            <div v-if="isManager()" class="row"><label v-if="p.photos.length < 6" class="btn" :class="{ busy }">{{ t('product.add_photo') }}<input type="file" accept="image/*" multiple class="sr" @change="upload" /></label><button v-if="at" class="btn" @click="cover(p.photos[at])">{{ t('product.cover') }}</button><button v-if="p.photos.length" class="btn danger" @click="drop(p.photos[at])">{{ t('delete') }}</button></div></section>
          <section class="panel pad"><dl class="kv"><template v-if="p.rentable"><dt>{{ t('f.rent_price') }}</dt><dd class="num">{{ money(p.rent_price) }}</dd><dt>{{ t('f.deposit') }}</dt><dd class="num">{{ money(p.deposit) }}</dd></template><template v-if="p.sellable"><dt>{{ t('f.sale_price') }}</dt><dd class="num">{{ money(p.sale_price) }}</dd></template><template v-if="p.cost !== undefined"><dt>{{ t('f.cost') }}</dt><dd class="num">{{ money(p.cost) }}</dd></template>
            <template v-if="p.kind === 'stock'"><dt>{{ t('f.qty') }}</dt><dd class="num" :class="{ bad: p.qty <= p.low_stock }">{{ p.qty }} <button v-if="isManager()" class="btn bare small adj" @click="adjusting = true">{{ t('product.adjust') }}</button></dd></template></dl><p v-if="p.notes" class="notes">{{ p.notes }}</p></section>
          <section v-if="p.kind === 'stock' && p.moves.length" class="panel"><header><h2>{{ t('product.moves') }}</h2></header><ul class="list"><li v-for="m in p.moves" :key="m.id" class="item"><span class="grow">{{ t(`move.${m.reason}`) }}<span class="small muted"><template v-if="m.no"> · {{ m.no }}</template><template v-if="m.note"> · {{ m.note }}</template><br />{{ dateTime(m.created_at) }} · {{ m.user_name }}</span></span><b class="num">{{ m.delta > 0 ? '+' : '' }}{{ m.delta }}</b></li></ul></section>
        </div>
      </div>
      <ProductForm v-if="editing" :product="p" @close="editing = false" @saved="editing = false; load()" />
      <Modal v-if="adjusting" slim :title="t('product.adjust')" @close="adjusting = false"><form id="adjust" class="stack" @submit.prevent="adjust"><label class="field"><span>{{ t('f.delta') }}</span><input v-model.number="adj.delta" class="input" type="number" step="1" required /></label><label class="field"><span>{{ t('f.notes') }}</span><input v-model="adj.note" class="input" maxlength="200" /></label></form><template #footer><button form="adjust" class="btn main" :disabled="busy">{{ t('save') }}</button></template></Modal>
    </template>
  </div>
</template>
<style scoped>
.cal { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 4px; text-align: center; }
.day { padding: 9px 0; border-radius: 6px; background: var(--sunken); display: grid; } .day small { font-size: 10px; line-height: 1; } .out { opacity: .4; } .today { box-shadow: inset 0 0 0 2px var(--ink); }
.full { background: var(--fill); color: var(--on-fill); } .full.buf { background: color-mix(in oklab, var(--fill) 42%, var(--surface)); color: var(--ink); } .part { background: var(--accent-soft); }
.key { width: 14px; height: 14px; border-radius: 4px; } .book { display: flex; gap: 10px; padding: 9px 0; flex-wrap: wrap; }
.big { width: 100%; max-height: 420px; object-fit: contain; border-radius: 8px; background: var(--sunken); } .pick { border: 2px solid transparent; border-radius: 8px; padding: 0; background: none; } .pick.on { border-color: var(--accent); } .pick .thumb { display: block; }
.sr { position: absolute; width: 1px; height: 1px; opacity: 0; } .adj { min-height: 0; padding: 0 4px; color: var(--accent); } .notes { white-space: pre-wrap; border-top: 1px solid var(--line); margin-top: 12px; padding-top: 12px; }
@media (max-width: 900px) { .split > :last-child { order: -1; } }
</style>

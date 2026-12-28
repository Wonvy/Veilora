<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { t } from '../i18n'
import { app, canOpen } from '../store'
const TOPICS = ['start', 'add', 'search', 'labels', 'calendar', 'board', 'print', 'visit', 'fittings', 'goods', 'order', 'money', 'referral', 'reward', 'commission', 'import', 'mobile', 'remote', 'users', 'brand', 'language', 'backup', 'update', 'problems']
const route = useRoute(), router = useRouter()
const guide = async () => { await router.push('/'); app.toured = false }
const q = ref('')
const shown = computed(() => TOPICS.map((id) => ({ id, title: t(`help.${id}.title`), body: t(`help.${id}.body`) })).filter((x) => (x.title + x.body).toLowerCase().includes(q.value.trim().toLowerCase())))
/** Numbered lines become one ordered list, "- " lines a bullet list, anything else a paragraph. */
function blocks(body: string) {
  const out: { tag: 'ol' | 'ul' | 'p'; lines: string[] }[] = []
  for (const line of body.split('\n').filter(Boolean)) {
    const tag = /^\d+\. /.test(line) ? 'ol' : line.startsWith('- ') ? 'ul' : 'p'
    const text = line.replace(/^(\d+\.|-) /, '')
    if (tag !== 'p' && out.at(-1)?.tag === tag) out.at(-1)!.lines.push(text)
    else out.push({ tag, lines: [text] })
  }
  return out
}
onMounted(() => nextTick(() => route.params.topic && document.getElementById(String(route.params.topic))?.scrollIntoView()))
const jump = (id: string) => document.getElementById(id)?.scrollIntoView({ behavior: 'smooth' })
</script>
<template>
  <div class="page">
    <div class="row between"><h1>{{ t('nav.help') }}</h1><button v-if="canOpen('/')" class="btn" @click="guide">{{ t('tour.again') }}</button><input v-model="q" class="input find" type="search" :placeholder="t('help.find')" /></div>
    <div class="cols"><nav class="toc"><button v-for="x in shown" :key="x.id" class="btn bare" @click="jump(x.id)">{{ x.title }}</button></nav>
      <div class="stack"><article v-for="x in shown" :id="x.id" :key="x.id" class="panel pad"><h2>{{ x.title }}</h2>
        <template v-for="(b, i) in blocks(x.body)" :key="i"><p v-if="b.tag === 'p'">{{ b.lines[0] }}</p><component :is="b.tag" v-else><li v-for="l in b.lines" :key="l">{{ l }}</li></component></template></article>
        <p v-if="!shown.length" class="panel empty">{{ t('help.none') }}</p></div></div>
  </div>
</template>
<style scoped>
.find { max-width: 280px; margin-left: auto; }
.row.between { justify-content: flex-start; }
.cols { display: grid; grid-template-columns: 200px minmax(0, 1fr); gap: 40px; align-items: start; }
.toc { position: sticky; top: calc(84px + var(--cap)); display: grid; }
.toc .btn { justify-content: flex-start; white-space: normal; text-align: left; color: var(--muted); }
article { max-width: 720px; scroll-margin-top: calc(78px + var(--cap)); line-height: 1.75; }
article h2 { font-size: 17px; }
article > :not(h2) { margin-top: 8px; }
ol, ul { padding-left: 22px; } ul { list-style: disc; }
@media (max-width: 760px) { .cols { grid-template-columns: minmax(0, 1fr); } .toc { display: none; } .find { max-width: none; } }
</style>

<script setup lang="ts">
/** The menu of a right click, or of a long press. The clear layer below it takes the click that closes it, so nothing underneath is opened by accident. */
export interface Action { label: string; run: () => unknown; danger?: boolean }
import { nextTick, onMounted, onUnmounted, ref } from 'vue'
const props = defineProps<{ x: number; y: number; name: string; groups: Action[][] }>()
const emit = defineEmits<{ close: [] }>()
const layer = ref<HTMLElement>(), menu = ref<HTMLElement>(), before = document.activeElement as HTMLElement | null
const close = () => { before?.focus({ preventScroll: true }); emit('close') }
const act = (a: Action) => { close(); a.run() }
onMounted(() => {
  layer.value!.showPopover()
  const el = menu.value!
  el.style.left = `${Math.max(8, Math.min(props.x, innerWidth - el.offsetWidth - 8))}px`
  el.style.top = `${Math.max(8, Math.min(props.y, innerHeight - el.offsetHeight - 8))}px`
  el.focus({ preventScroll: true })
  addEventListener('resize', close)
})
onUnmounted(() => removeEventListener('resize', close))
function move(e: KeyboardEvent) {
  const all = [...menu.value!.querySelectorAll('button')], at = all.indexOf(document.activeElement as HTMLButtonElement)
  const to = ({ ArrowDown: at + 1, ArrowUp: at < 0 ? -1 : at - 1, Home: 0, End: -1 } as Record<string, number>)[e.key]
  if (to !== undefined) { e.preventDefault(); all.at(to % all.length)?.focus() }
  else if (e.key === 'Escape' || e.key === 'Tab') { e.preventDefault(); close() }
}
/** Another right click elsewhere moves the menu there. */
async function again(e: MouseEvent) {
  close()
  await nextTick()
  document.elementFromPoint(e.clientX, e.clientY)?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: e.clientX, clientY: e.clientY }))
}
</script>
<template>
  <div ref="layer" class="layer" popover="manual" @click.self="close" @contextmenu.self.prevent="again" @wheel.self.passive="close">
    <div ref="menu" class="menu" role="menu" tabindex="-1" :aria-label="name" @keydown="move">
      <div v-for="(g, i) in groups.filter((x) => x.length)" :key="i" class="group" role="group"><button v-for="a in g" :key="a.label" type="button" role="menuitem" tabindex="-1" :class="{ danger: a.danger }" @click="act(a)">{{ a.label }}</button></div>
    </div>
  </div>
</template>
<style scoped>
.layer { position: fixed; inset: 0; width: auto; height: auto; max-width: none; max-height: none; margin: 0; padding: 0; border: 0; background: none; overflow: hidden; }
.menu { position: absolute; min-width: 170px; max-width: calc(100vw - 16px); max-height: calc(100dvh - 16px); overflow: auto; padding: 6px; border-radius: var(--r-l); background: var(--surface); color: var(--ink); box-shadow: var(--lift), 0 0 0 1px var(--line); outline: 0; }
.group + .group { margin-top: 5px; padding-top: 5px; border-top: 1px solid var(--line); }
button { display: block; width: 100%; padding: 7px 12px; border: 0; border-radius: var(--r-s); background: none; color: inherit; text-align: left; white-space: nowrap; cursor: pointer; }
button:is(:hover, :focus-visible) { background: var(--sunken); outline: 0; }
.danger { color: var(--bad); }
[data-touch] button { min-height: 44px; }
</style>

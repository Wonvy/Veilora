// The window has no title bar of its own on Windows. Its buttons are drawn here, by the shell, so that
// the window can be moved and closed even when the page did not load. Pages leave room for them with --win.
;(() => {
  if (window.top !== window) return
  const zh = navigator.language.startsWith('zh')
  const call = (name) => window.__TAURI_INTERNALS__.invoke(`plugin:window|${name}`, { label: 'main' })
  const BAR = 60
  const NOT_BAR = 'a, button, input, select, textarea, label, summary, dialog, [role=dialog], .pop, .tour, .edge'
  const free = (e) => e.button === 0 && e.clientY < BAR && e.target instanceof Element && !e.target.closest(NOT_BAR) && e.target.id !== 'veilora-frame'
  let from = null
  addEventListener('mousedown', (e) => { from = free(e) ? e : null; if (from && e.detail === 2) { from = null; call('toggle_maximize') } }, true)
  addEventListener('mousemove', (e) => {
    // Only a real movement drags, so that a double click still arrives.
    if (from && e.buttons === 1 && Math.abs(e.clientX - from.clientX) + Math.abs(e.clientY - from.clientY) > 3) { from = null; call('start_dragging') }
  }, true)
  addEventListener('mouseup', () => (from = null), true)

  const draw = () => {
    if (document.getElementById('veilora-frame')) return
    const host = document.createElement('div')
    host.id = 'veilora-frame'
    const root = host.attachShadow({ mode: 'closed' })
    const css = new CSSStyleSheet()
    css.replaceSync(`
      :host { all: initial; position: fixed; top: 0; right: 0; z-index: 2147483647; display: flex; color: var(--ink, #555); }
      button { all: unset; width: 44px; height: 34px; display: grid; place-items: center; }
      button:hover { background: color-mix(in srgb, currentColor 10%, transparent); }
      button:active { background: color-mix(in srgb, currentColor 18%, transparent); }
      button:last-child:hover { background: #c42b1c; color: #fff; }
      svg { width: 10px; height: 10px; fill: none; stroke: currentColor; }`)
    root.adoptedStyleSheets = [css]
    const NS = 'http://www.w3.org/2000/svg'
    const button = (label, name, d) => {
      const b = document.createElement('button'), s = document.createElementNS(NS, 'svg'), p = document.createElementNS(NS, 'path')
      b.tabIndex = -1
      b.title = label
      b.setAttribute('aria-label', label)
      s.setAttribute('viewBox', '0 0 10 10')
      p.setAttribute('d', d)
      s.append(p)
      b.append(s)
      b.onclick = () => call(name)
      root.append(b)
      return p
    }
    button(zh ? '最小化' : 'Minimize', 'minimize', 'M0 5.5h10')
    const box = button(zh ? '最大化或还原' : 'Maximize or restore', 'toggle_maximize', 'M.5.5h9v9h-9z')
    button(zh ? '关闭' : 'Close', 'close', 'M.5.5l9 9M9.5.5l-9 9')
    document.documentElement.append(host)
    document.documentElement.style.setProperty('--win', '132px')
    document.documentElement.dataset.framed = ''
    const state = () => call('is_maximized').then((m) => box.setAttribute('d', m ? 'M.5 2.500h7v7h-7zM2.500 2.500v-2h7v7h-2' : 'M.5.5h9v9h-9z')).catch(() => {})
    addEventListener('resize', state)
    state()
  }
  if (document.documentElement && document.readyState !== 'loading') draw()
  else addEventListener('DOMContentLoaded', draw)
})()

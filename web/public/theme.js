// Runs before first paint so a dark-theme device never flashes white.
;(function () {
  var t = localStorage.getItem('theme')
  if (t !== 'light' && t !== 'dark') t = matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
  document.documentElement.dataset.theme = t
})()

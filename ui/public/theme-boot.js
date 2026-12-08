// Runs before the first paint so the saved theme is on the page from the start (no flash).
// A separate file because the app's content policy does not allow inline scripts.
;(function () {
  var mode = 'light'
  try { mode = localStorage.getItem('berger-theme') || 'light' } catch (e) {}
  var dark = mode === 'dark' || (mode === 'system' && matchMedia('(prefers-color-scheme: dark)').matches)
  document.documentElement.setAttribute('data-theme', dark ? 'dark' : 'light')
})()

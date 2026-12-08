import { listen } from './lib.js'

// Game download progress per pack id, fed by the "install-progress" event from Rust.
export const installs = $state({})
export function watchInstalls() {
  listen('install-progress', (e) => (installs[e.id] = e))
}

// One small message at the bottom right.
export const toast = $state({ text: '', bad: false })
let timer
export function say(text, bad = false) {
  toast.text = text
  toast.bad = bad
  clearTimeout(timer)
  timer = setTimeout(() => (toast.text = ''), bad ? 8000 : 4000)
}

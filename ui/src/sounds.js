// Tiny interface sounds, made with the browser's own audio. Nothing is downloaded and nothing is stored.
// Each sound is a quick blip of one or two notes at a low volume. They only play after a click or key press.

export const SOUNDS = {
  click: { notes: [640], type: 'triangle', len: 0.05, gain: 0.035 },
  tab: { notes: [470], type: 'sine', len: 0.05, gain: 0.04 },
  toggle: { notes: [520, 740], type: 'triangle', len: 0.04, gain: 0.035 },
  primary: { notes: [520, 780], type: 'triangle', len: 0.06, gain: 0.04 },
  danger: { notes: [300, 230], type: 'triangle', len: 0.06, gain: 0.04 }
}

// Which sound a pressed control gets. `el` is the button (or link, or switch) that was pressed.
export function kindOf(el) {
  const has = (c) => !!el.classList?.contains(c)
  if (has('bad') || has('trash')) return 'danger'
  if (el.getAttribute?.('role') === 'switch' || el.type === 'checkbox' || has('toggle')) return 'toggle'
  if (has('primary') || has('play')) return 'primary'
  if (el.parentElement?.classList?.contains('tabs') || el.getAttribute?.('role') === 'tab') return 'tab'
  return 'click'
}

let ctx = null
export function play(kind) {
  const s = SOUNDS[kind] ?? SOUNDS.click
  try {
    ctx ??= new (window.AudioContext || window.webkitAudioContext)()
    if (ctx.state === 'suspended') ctx.resume()
    const t0 = ctx.currentTime
    s.notes.forEach((f, i) => {
      const o = ctx.createOscillator()
      const g = ctx.createGain()
      const t = t0 + i * s.len * 0.8
      o.type = s.type
      o.frequency.value = f
      g.gain.setValueAtTime(0.0001, t)
      g.gain.exponentialRampToValueAtTime(s.gain, t + 0.006)
      g.gain.exponentialRampToValueAtTime(0.0001, t + s.len)
      o.connect(g).connect(ctx.destination)
      o.start(t)
      o.stop(t + s.len + 0.02)
    })
  } catch { /* no audio available: stay quiet */ }
}

let watching = false
// Plays a sound for every press on a button, link or switch while `isOn()` says so.
export function watchClicks(isOn) {
  if (watching || typeof document === 'undefined') return
  watching = true
  document.addEventListener('click', (e) => {
    if (!isOn() || !e.isTrusted) return
    const el = e.target?.closest?.('button,a,[role=switch],[role=tab],input[type=checkbox]')
    if (!el || el.disabled || el.getAttribute('aria-disabled') === 'true') return
    play(kindOf(el))
  }, true)
}

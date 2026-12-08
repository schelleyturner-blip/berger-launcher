<script>
  import { call } from './lib.js'
  import { say } from './store.svelte.js'
  import { disabledFor, next } from './bisect.js'
  let { pack, onchange } = $props()
  let suspects = $state(null) // null means the wizard is not running
  let off = $state([]) // files this wizard turned off
  let found = $state('')

  const flip = (base, enable) => call('toggle_content', { id: pack.id, kind: 'mod', name: enable ? base + '.disabled' : base })

  async function apply(list) {
    const want = new Set(disabledFor(list))
    for (const b of off) if (!want.has(b)) await flip(b, true)
    for (const b of want) if (!off.includes(b)) await flip(b, false)
    off = [...want]
    onchange?.()
  }
  async function start() {
    const mods = (await call('list_content', { id: pack.id, kind: 'mod' })).filter((m) => m.enabled).map((m) => m.name)
    if (mods.length < 2) return say('Add at least two mods first.', true)
    found = ''
    suspects = mods
    off = []
    try { await apply(mods) } catch (e) { say(String(e), true) }
  }
  async function answer(crashed) {
    const s = next(suspects, crashed)
    try {
      if (s.length === 1) {
        for (const b of off) await flip(b, true)
        off = []
        suspects = null
        found = s[0]
        onchange?.()
      } else {
        suspects = s
        await apply(s)
      }
    } catch (e) { say(String(e), true) }
  }
  async function cancel() {
    try { for (const b of off) await flip(b, true) } catch (e) { say(String(e), true) }
    off = []; suspects = null; onchange?.()
  }
  async function turnOff() { await flip(found, false); found = ''; onchange?.() }
</script>

<div class="card box">
  <div style="font-weight:500">Find the crashing mod</div>
  {#if suspects}
    <div class="muted">{suspects.length} mods left to check. Berger turned half of them off. Start the game and see if it still crashes.</div>
    <div style="display:flex;gap:8px">
      <button class="btn solid" onclick={() => answer(true)}>It still crashes</button>
      <button class="btn" onclick={() => answer(false)}>It works now</button>
      <button class="btn" onclick={cancel}>Cancel and turn everything back on</button>
    </div>
  {:else if found}
    <div>The likely culprit is <b>{found}</b>. Everything else is back on.</div>
    <div style="display:flex;gap:8px"><button class="btn solid" onclick={turnOff}>Turn it off</button><button class="btn" onclick={() => (found = '')}>Leave it on</button></div>
  {:else}
    <div class="muted">If the pack crashes and you do not know why, Berger can turn mods off in halves until it finds the one. It takes a few launches.</div>
    <div><button class="btn" onclick={start}>Start</button></div>
  {/if}
</div>

<style>
  .box{padding:16px;display:flex;flex-direction:column;gap:10px}
</style>

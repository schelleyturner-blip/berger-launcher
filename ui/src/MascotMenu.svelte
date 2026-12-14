<script>
  import { prefs, savePref, speak } from './store.svelte.js'
  import { seasonNow, hatName } from './hats.js'

  // The little menu that opens when you right click the mascot.
  let { x, y, onclose } = $props()
  const hat = $derived(hatName[seasonNow()])
  const left = $derived(Math.min(x, (typeof window !== 'undefined' ? window.innerWidth : 1000) - 230))
  const top = $derived(Math.min(y, (typeof window !== 'undefined' ? window.innerHeight : 800) - 150))
  function pick(fn) { fn(); onclose() }
  function key(e) { if (e.key === 'Escape') onclose() }
</script>

<svelte:window onkeydown={key} />
<div class="catch" role="presentation" onclick={onclose} oncontextmenu={(e) => { e.preventDefault(); onclose() }}></div>
<div class="mm modal" role="menu" aria-label="Mascot" style="left:{left}px;top:{top}px">
  <button role="menuitem" onclick={() => pick(() => savePref({ mascot_hats: !prefs.hats }))}>
    <span>Seasonal hats</span><span class="mono state">{prefs.hats ? `On, ${hat}` : 'Off'}</span>
  </button>
  <button role="menuitem" onclick={() => pick(() => savePref({ ui_sounds: !prefs.sounds }))}>
    <span>Interface sounds</span><span class="mono state">{prefs.sounds ? 'On' : 'Off'}</span>
  </button>
  <button role="menuitem" onclick={() => pick(() => speak('joke', 10000))}><span>Tell me a joke</span></button>
</div>

<style>
  .catch{position:fixed;inset:0;z-index:85}
  .mm{position:fixed;z-index:90;min-width:220px;padding:6px;display:flex;flex-direction:column;gap:2px}
  .mm button{display:flex;justify-content:space-between;gap:16px;align-items:center;background:none;border:0;border-radius:6px;padding:8px 10px;color:var(--text-1);font-size:13px;text-align:left}
  .mm button:hover{background:var(--bg-hover)}
  .state{font-size:11px;color:var(--text-2)}
</style>

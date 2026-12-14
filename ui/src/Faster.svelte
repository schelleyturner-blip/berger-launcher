<script>
  import { call, fmtSize } from './lib.js'
  import { say } from './store.svelte.js'

  // "Make it faster": shows what would help this pack and changes nothing until each part is turned on and applied.
  let { pack, ov, onsave, ondone, onclose } = $props()
  let plan = $state(null)
  let fail = $state('')
  let busy = $state(false)
  let useRam = $state(true)
  let useFlags = $state(true)
  let picked = $state({})

  async function load() {
    try {
      plan = await call('speed_plan', { id: pack.id })
      useRam = plan.ram.verdict !== 'ok'
      useFlags = plan.flags.change
      picked = Object.fromEntries(plan.mods.filter((m) => m.state === 'add').map((m) => [m.slug, true]))
    } catch (e) { fail = String(e) }
  }
  load()

  const gb = (mb) => (mb / 1024).toFixed(mb % 1024 ? 1 : 0) + ' GB'
  const addable = $derived(plan ? plan.mods.filter((m) => m.state === 'add') : [])
  const chosen = $derived(addable.filter((m) => picked[m.slug]))
  const anything = $derived(plan && ((useRam && plan.ram.verdict !== 'ok') || (useFlags && plan.flags.change) || chosen.length > 0))
  const note = {
    have: 'Already in this pack',
    have_other: 'Something that does the same job is already in',
    none: 'Not made for this Minecraft version yet'
  }
  const ramText = $derived(
    !plan ? '' :
    plan.ram.verdict === 'raise' ? `This pack has ${plan.ram.mod_count} mods and is set to ${gb(plan.ram.current_mb)}. That is likely too little, so the game can stutter or crash.` :
    plan.ram.verdict === 'lower' ? `This pack is set to ${gb(plan.ram.current_mb)}, far more than it needs. Too much makes the game pause for longer while Java tidies up.` :
    `${gb(plan.ram.current_mb)} is a good fit for ${plan.ram.mod_count} mods.`
  )

  async function apply() {
    busy = true
    const done = []
    try {
      const patch = {}
      if (useRam && plan.ram.verdict !== 'ok') { patch.memory_mb = plan.ram.suggested_mb; done.push('memory') }
      if (useFlags && plan.flags.change) { patch.jvm_preset = plan.flags.suggested; done.push('Java flags') }
      if (Object.keys(patch).length) await onsave(patch)
      let added = []
      for (const m of chosen) {
        try { const r = await call('install_project', { id: pack.id, project: m.slug, kind: 'mod' }); added.push(...r.map((x) => x.title)) } catch { /* one missing mod should not stop the rest */ }
      }
      if (added.length) done.push(added.join(', '))
      say(done.length ? 'Done: ' + done.join(' and ') + '.' : 'Nothing needed changing.')
      ondone?.()
      onclose()
    } catch (e) { say(String(e), true) }
    busy = false
  }
  function key(e) { if (e.key === 'Escape') onclose() }
</script>

<svelte:window onkeydown={key} />
<div class="scrim back" role="presentation" onclick={onclose}>
  <div class="modal box" role="dialog" aria-modal="true" aria-labelledby="fs-t" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <h2 id="fs-t">Make {pack.name} faster</h2>
    {#if fail}
      <div class="muted">{fail}</div>
      <div class="row"><button class="btn" onclick={onclose}>Close</button></div>
    {:else if !plan}
      <div class="muted">Checking this pack...</div>
    {:else}
      <div class="muted">Berger checked memory, Java settings and mods. Nothing changes until you press Apply.</div>

      <section class="part">
        <label class="head"><input type="checkbox" bind:checked={useRam} disabled={plan.ram.verdict === 'ok'} /> <span>Memory</span>
          {#if plan.ram.verdict !== 'ok'}<span class="to mono">{gb(plan.ram.current_mb)} to {gb(plan.ram.suggested_mb)}</span>{:else}<span class="ok mono">Good</span>{/if}
        </label>
        <div class="muted">{ramText}</div>
        {#if plan.ram.suggested_mb * 2 > plan.ram.total_mb}<div class="muted">Your computer has {gb(plan.ram.total_mb)}. Berger never gives the game more than half, so Windows and other apps keep room.</div>{/if}
      </section>

      <section class="part">
        <label class="head"><input type="checkbox" bind:checked={useFlags} disabled={!plan.flags.change} /> <span>Java flags</span>
          {#if plan.flags.change}<span class="to mono">Optimized</span>{:else}<span class="ok mono">{plan.flags.current === 'custom' ? 'Your own' : 'Already on'}</span>{/if}
        </label>
        <div class="muted">A tuned set of Java options that smooths out the small freezes from garbage collection. {plan.flags.current === 'custom' ? 'You set your own flags, so Berger leaves them alone.' : ''}</div>
      </section>

      <section class="part">
        <div class="head"><span>Performance mods</span></div>
        {#if plan.mods.length === 0}
          <div class="muted">Vanilla has no mods to add. Make a Fabric pack if you want Sodium and friends.</div>
        {:else}
          {#each plan.mods as m (m.slug)}
            <label class="mod" class:off={m.state !== 'add'}>
              <input type="checkbox" disabled={m.state !== 'add'} checked={m.state === 'add' ? !!picked[m.slug] : m.state === 'have' || m.state === 'have_other'} onchange={(e) => (picked[m.slug] = e.currentTarget.checked)} />
              <span class="mt"><b>{m.title}</b><span class="muted"> {m.state === 'add' ? m.why : note[m.state]}</span></span>
            </label>
          {/each}
        {/if}
      </section>

      <div class="row">
        <button class="btn primary" disabled={busy || !anything} onclick={apply}>{busy ? 'Working...' : anything ? 'Apply' : 'Nothing to change'}</button>
        <button class="btn" onclick={onclose}>Cancel</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .back{display:grid;place-items:center}
  .box{width:min(560px,calc(100vw - 48px));max-height:calc(100vh - 64px);overflow:auto;padding:20px 24px;display:flex;flex-direction:column;gap:12px}
  h2{margin:0;font-size:16px;font-weight:500;line-height:24px}
  .part{display:flex;flex-direction:column;gap:4px;padding:12px;border:1px solid var(--line);border-radius:var(--r-card, 8px);background:var(--bg-raised)}
  .head{display:flex;align-items:center;gap:8px;font-weight:500}
  .to,.ok{margin-left:auto;font-size:12px}
  .to{color:var(--accent)}
  .ok{color:var(--good, var(--muted))}
  .mod{display:flex;gap:8px;align-items:flex-start;padding:4px 0}
  .mod.off{opacity:.65}
  .mt{display:flex;flex-direction:column}
  .row{display:flex;gap:8px}
</style>

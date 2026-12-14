<script>
  import { call, onDrop } from './lib.js'
  import { say, loadCover, ui } from './store.svelte.js'
  import Toggle from './Toggle.svelte'
  import Cover from './Cover.svelte'
  import BurgerCovers from './BurgerCovers.svelte'
  // Rename, cover art, notes, copy and update-notice mute for one pack. `pack` is replaced by `onchange` after edits.
  let { pack, onchange, onduplicated } = $props()

  // svelte-ignore state_referenced_locally
  let name = $state(pack.name)
  // svelte-ignore state_referenced_locally
  let notes = $state(pack.notes ?? '')
  let shots = $state([])
  let picking = $state(false)
  let armed = $state(false)
  let copy = $state({ open: false, name: '', worlds: false })
  let timer

  async function rename() {
    const n = name.trim()
    if (n === pack.name) return
    try { await call('rename_instance', { id: pack.id, name: n }); onchange?.() } catch (e) { say(String(e), true); name = pack.name }
  }
  function saveNotes() {
    clearTimeout(timer)
    timer = setTimeout(() => call('set_notes', { id: pack.id, notes }).then(() => onchange?.()).catch((e) => say(String(e), true)), 600)
  }
  async function pick() {
    picking = !picking
    if (picking && !shots.length) shots = (await call('list_screenshots', { id: pack.id }).catch(() => [])) ?? []
  }
  const done = async () => { await loadCover({ ...pack, cover: true }, true); onchange?.() }
  async function fromShot(s) {
    try { await call('set_cover_screenshot', { id: pack.id, name: s.name }); picking = false; pack.cover = true; await done() } catch (e) { say(String(e), true) }
  }
  async function fromBurger(data) {
    try { await call('set_cover_data', { id: pack.id, data }); pack.cover = true; await done(); say('Cover updated.') } catch (e) { say(String(e), true) }
  }
  async function clear() {
    await call('clear_cover', { id: pack.id }).catch((e) => say(String(e), true))
    pack.cover = false
    await loadCover(pack, true)
    onchange?.()
  }

  // While armed, a picture dropped on the window becomes the cover.
  $effect(() => {
    ui.coverDrop = armed
    if (!armed) return
    let off
    onDrop(async (e) => {
      if (e.type !== 'drop') return
      armed = false
      const f = e.paths?.[0]
      if (!f) return
      try { await call('set_cover_file', { id: pack.id, path: f }); pack.cover = true; await done(); say('Cover updated.') } catch (err) { say(String(err), true) }
    }).then((f) => (off = f))
    return () => { off?.(); ui.coverDrop = false }
  })

  async function duplicate() {
    try {
      const c = await call('duplicate_instance', { id: pack.id, name: copy.name || pack.name + ' copy', withWorlds: copy.worlds })
      copy.open = false
      say(`Made ${c.name}.`)
      onduplicated?.(c)
    } catch (e) { say(String(e), true) }
  }
  async function gameSync(v) {
    await call('set_game_sync', { id: pack.id, share: v }).catch((e) => say(String(e), true))
    pack.no_game_sync = !v
    onchange?.()
  }
  async function accept(v) {
    await call('set_accept_updates', { id: pack.id, on: v }).catch((e) => say(String(e), true))
    pack.link.accept_updates = v
    onchange?.()
  }
  async function mute(v) {
    await call('mute_pack_updates', { id: pack.id, muted: v }).catch((e) => say(String(e), true))
    pack.mute_updates = v
    onchange?.()
  }
</script>

<div class="card sec edit">
  <h2>Pack</h2>
  <div class="field">
    <div><div class="name">Name</div><div class="hint">Only changes what Berger shows. Your files stay where they are.</div></div>
    <input class="in" style="width:260px" bind:value={name} onchange={rename} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} aria-label="Pack name" maxlength="60" />
  </div>
  <div class="field col">
    <div><div class="name">Cover</div><div class="hint">Shown on Home. Any picture is cropped to fit.</div></div>
    <div class="cover-row">
      <div style="width:200px"><Cover {pack} height={112} radius={4} /></div>
      <div style="display:flex;flex-direction:column;gap:8px;align-items:flex-start">
        <button class="btn" onclick={pick}>{picking ? 'Hide screenshots' : 'Use a screenshot'}</button>
        <button class="btn" class:accent={armed} onclick={() => (armed = !armed)}>{armed ? 'Now drop a picture here...' : 'Choose a picture'}</button>
        {#if pack.cover}<button class="btn" onclick={clear}>Remove cover</button>{/if}
      </div>
    </div>
    <div class="muted" style="font-size:12px">Or pick a burger:</div>
    <BurgerCovers onpick={fromBurger} />
    {#if armed}<div class="muted" style="font-size:12px">Drag a PNG, JPG or WebP onto this window.</div>{/if}
    {#if picking}
      {#if shots.length === 0}<div class="muted" style="font-size:13px">No screenshots in this pack yet. Press F2 in the game.</div>
      {:else}<div class="shots">{#each shots.slice(0, 12) as s (s.name)}<button class="sh mono" onclick={() => fromShot(s)}>{s.name.replace(/\.(png|jpe?g)$/i, '')}</button>{/each}</div>{/if}
    {/if}
  </div>
  <div class="field col">
    <div><div class="name">Notes</div><div class="hint">Anything you want to remember about this pack.</div></div>
    <textarea class="in" style="font-family:inherit;font-size:13px" bind:value={notes} oninput={saveNotes} maxlength="2000" aria-label="Notes"></textarea>
  </div>
  <div class="field">
    <div><div class="name">Update notices</div><div class="hint">Tell me when mods in this pack have updates. Turn off for a pack you keep frozen.</div></div>
    <Toggle on={!pack.mute_updates} label="Update notices for this pack" onchange={(v) => mute(!v)} />
  </div>
  <div class="field">
    <div><div class="name">Share game settings</div><div class="hint">When sharing is on in Settings, this pack takes your shared options, servers and resource packs. Turn off to give this pack its own.</div></div>
    <Toggle on={!pack.no_game_sync} label="Share game settings with this pack" onchange={gameSync} />
  </div>
  {#if pack.link}
  <div class="field">
    <div><div class="name">Accept updates from the sender</div><div class="hint">This pack came from a friend's code. When on, a newer code from them can update it, after a backup. Off until you turn it on.</div></div>
    <Toggle on={pack.link.accept_updates} label="Accept updates from the sender" onchange={accept} />
  </div>
  {/if}
  <div class="field col">
    <div style="display:flex;justify-content:space-between;align-items:center">
      <div><div class="name">Make a copy</div><div class="hint">Same mods and settings under a new name. Handy before trying something risky.</div></div>
      {#if !copy.open}<button class="btn" onclick={() => (copy = { open: true, name: pack.name + ' copy', worlds: false })}>Copy this pack</button>{/if}
    </div>
    {#if copy.open}
      <div style="display:flex;gap:10px;align-items:center;flex-wrap:wrap">
        <input class="in" style="width:240px" bind:value={copy.name} aria-label="Name of the copy" maxlength="60" />
        <label class="muted" style="font-size:13px"><input type="checkbox" bind:checked={copy.worlds} /> Include worlds</label>
        <button class="btn solid" onclick={duplicate}>Copy</button>
        <button class="btn" onclick={() => (copy.open = false)}>Cancel</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .edit{margin-bottom:0}
  .field.col{flex-direction:column;align-items:stretch;gap:10px}
  .cover-row{display:flex;gap:16px;align-items:flex-start}
  .shots{display:flex;flex-wrap:wrap;gap:6px}
  .sh{padding:4px 8px;background:none;border:1px solid var(--line2);border-radius:5px;font-size:11px;color:var(--mute)}
  .sh:hover{border-color:var(--accent);color:var(--text)}
</style>

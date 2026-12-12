<script>
  import { call, onDrop, badgeCape, badgeColors } from './lib.js'
  import { accounts, say } from './store.svelte.js'
  import Skin3D from './Skin3D.svelte'

  let { onaccount } = $props()

  let profile = $state(null)
  let skinPic = $state('') // the skin you wear now, as a picture the viewer can always draw
  let capePics = $state({}) // cape id to picture
  let saved = $state([]) // skins kept in Berger
  let savedPics = $state({}) // saved skin id to picture
  let pick = $state('now') // 'now' is the skin on Minecraft, otherwise a saved skin id
  let pending = $state(null) // a skin file chosen or dropped: { path, data, name }
  let variant = $state('classic')
  let trying = $state(undefined) // undefined: no cape picked to try. null: trying no cape. 'badge': the Berger badge. string: a Mojang cape.
  let over = $state(false)
  let busy = $state(false)
  let armed = $state(false)

  // The burger badge is Berger's own cape. It shows here and nowhere else.
  let badgeBg = $state(badgeColors[0])
  try { const v = localStorage.getItem('berger-badge-bg'); if (badgeColors.includes(v)) badgeBg = v } catch {}
  const badgePic = $derived(badgeCape(badgeBg))
  function setBadgeBg(c) { badgeBg = c; try { localStorage.setItem('berger-badge-bg', c) } catch {} }
  function pickCape(v) {
    trying = v
    try { localStorage.setItem('berger-cape', v === 'badge' ? 'badge' : '') } catch {}
  }

  const active = $derived(accounts.list.find((a) => a.active) ?? accounts.list[0])
  const skin = $derived(profile?.skins?.find((s) => s.state === 'ACTIVE') ?? profile?.skins?.[0])
  const worn = $derived(profile?.capes?.find((c) => c.state === 'ACTIVE')?.id ?? null)
  const shownCape = $derived(trying === undefined ? worn : trying)
  const capeSrc = $derived(shownCape === 'badge' ? badgePic : (capePics[shownCape] ?? ''))
  const capeChanged = $derived(trying !== undefined && trying !== 'badge' && trying !== worn)
  const keep = $derived(saved.find((s) => s.id === pick))
  // What the 3D model wears: a file being tried, a saved skin, or the skin on Minecraft.
  const shown = $derived(pending ? { src: pending.data, slim: variant === 'slim' } : keep ? { src: savedPics[keep.id] ?? '', slim: keep.variant === 'slim' } : { src: skinPic, slim: skin?.variant === 'SLIM' })

  // Mojang gives each picture as a web address. The backend turns it into data, so it always draws.
  async function pic(url) {
    try { return url ? await call('texture_data', { url }) : '' } catch { return '' }
  }
  async function loadSaved() {
    saved = (await call('saved_skins').catch(() => [])) ?? []
    for (const s of saved) if (!savedPics[s.id]) savedPics[s.id] = await call('saved_skin_data', { id: s.id }).catch(() => '')
    if (pick !== 'now' && !saved.some((s) => s.id === pick)) pick = 'now'
  }
  async function load() {
    profile = null
    skinPic = ''
    capePics = {}
    trying = undefined
    try { if (localStorage.getItem('berger-cape') === 'badge') trying = 'badge' } catch {}
    loadSaved()
    if (!active) return
    try {
      profile = await call('skin_profile', { account: active.id })
    } catch (e) {
      say(String(e), true)
      return
    }
    const s = profile.skins?.find((x) => x.state === 'ACTIVE') ?? profile.skins?.[0]
    skinPic = await pic(s?.url)
    for (const c of profile.capes ?? []) capePics[c.id] = await pic(c.url)
  }
  $effect(() => { active?.id; load() })

  async function tryFile(path) {
    try {
      const data = await call('skin_file_data', { path })
      pending = { path, data, name: '' }
      variant = 'classic'
    } catch (e) { say(String(e), true) }
  }
  async function add() {
    const f = await call('pick_skin_file').catch(() => null)
    if (f) await tryFile(f)
  }
  async function wearFile() {
    busy = true
    try {
      await call('upload_skin', { account: active.id, path: pending.path, variant })
      pending = null
      say('Skin changed.')
      await load()
    } catch (e) { say(String(e), true) }
    busy = false
  }
  async function keepFile() {
    try {
      const s = await call('save_skin', { path: pending.path, name: pending.name, variant })
      pending = null
      await loadSaved()
      pick = s.id
      say('Saved to your skins.')
    } catch (e) { say(String(e), true) }
  }
  async function wearKept() {
    busy = true
    try {
      await call('wear_saved_skin', { account: active.id, id: keep.id })
      pick = 'now'
      say('Skin changed.')
      await load()
    } catch (e) { say(String(e), true) }
    busy = false
  }
  async function rename(e) {
    try { await call('rename_saved_skin', { id: keep.id, name: e.currentTarget.value }); await loadSaved() } catch (err) { say(String(err), true) }
  }
  async function del() {
    if (!armed) { armed = true; setTimeout(() => (armed = false), 3000); return }
    armed = false
    try { await call('delete_saved_skin', { id: keep.id }); pick = 'now'; await loadSaved() } catch (e) { say(String(e), true) }
  }
  async function wear() {
    busy = true
    try {
      await call('set_cape', { account: active.id, cape: trying })
      say(trying ? 'Cape changed.' : 'Cape taken off.')
      await load()
    } catch (e) { say(String(e), true) }
    busy = false
  }

  // Drop a skin .png anywhere on this screen to try it on. Nothing changes until you press the button.
  $effect(() => {
    let off
    onDrop(async (e) => {
      if (e.type === 'enter' || e.type === 'over') over = true
      else if (e.type === 'leave') over = false
      else if (e.type === 'drop') {
        over = false
        const f = e.paths?.find((p) => /\.png$/i.test(p))
        if (!f) return say('Drop a skin as a .png file.', true)
        if (!active) return say('Sign in first.', true)
        await tryFile(f)
      }
    }).then((f) => (off = f))
    return () => off?.()
  })
</script>

<section class="page">
  <h1>Skins</h1>

  {#if !active}
    <div class="card box">
      <div style="font-weight:500">Not signed in</div>
      <div class="muted">Sign in with your Microsoft account to see and change your skin and cape.</div>
      <div><button class="btn solid" onclick={onaccount}>Go to Accounts</button></div>
    </div>
  {:else}
    <div class="card box">
      <div class="show">
        <div class="stage">
          {#if shown.src}<Skin3D src={shown.src} cape={capeSrc} slim={shown.slim} turn={false} swing={false} />
          {:else}<div class="muted" style="padding:120px 0;text-align:center">{profile ? 'Could not load your skin.' : 'Loading your skin'}</div>{/if}
        </div>
        <div class="side">
          {#if pending}
            <div style="font-weight:500">Trying a new skin</div>
            <div class="muted">This is only a preview. Your real skin does not change until you press the button.</div>
            <div class="arms"><span class="muted">Arms</span><select class="in" bind:value={variant} aria-label="Arm style"><option value="classic">Classic</option><option value="slim">Slim</option></select></div>
            <input class="in name" placeholder="Name it, to keep it" maxlength="40" bind:value={pending.name} aria-label="Skin name" />
            <div class="acts"><button class="btn solid" disabled={busy} onclick={wearFile}>Wear this skin</button><button class="btn" onclick={keepFile}>Save to my skins</button><button class="btn" onclick={() => (pending = null)}>Back</button></div>
          {:else if keep}
            <input class="in name" value={keep.name} maxlength="40" onchange={rename} aria-label="Skin name" />
            <div class="muted">A skin you kept, with {keep.variant} arms. Your real skin does not change until you press the button.</div>
            <div class="acts"><button class="btn solid" disabled={busy} onclick={wearKept}>Wear this skin</button><button class="btn" class:bad={armed} onclick={del}>{armed ? 'Sure?' : 'Delete'}</button></div>
          {:else}
            <div style="font-weight:500">{active.name}</div>
            <div class="muted">This is the skin you wear now{skin ? `, with ${skin.variant?.toLowerCase() || 'classic'} arms` : ''}. Drag the model to turn it.</div>
            <div class="drop"><b>Drop a skin here to try it on</b><span class="muted">A 64 by 64 .png. You see it in 3D first.</span></div>
          {/if}
        </div>
      </div>
    </div>

    <div class="label">YOUR SKINS</div>
    <div class="card box">
      <div class="tiles">
        <button class="sk" class:on={pick === 'now' && !pending} onclick={() => { pick = 'now'; pending = null }}>
          <span class="head" style={skinPic ? `background-image:url("${skinPic}")` : ''} aria-hidden="true"></span><span class="nm">On Minecraft</span><span class="tag">Wearing</span>
        </button>
        {#each saved as s (s.id)}
          <button class="sk" class:on={pick === s.id && !pending} onclick={() => { pick = s.id; pending = null }}>
            <span class="head" style={savedPics[s.id] ? `background-image:url("${savedPics[s.id]}")` : ''} aria-hidden="true"></span><span class="nm">{s.name}</span><span class="tag">{s.variant === 'slim' ? 'Slim' : 'Classic'}</span>
          </button>
        {/each}
        <button class="sk add" onclick={add}><span class="plus" aria-hidden="true">+</span><span class="nm">Add a skin</span><span class="tag">Pick a .png</span></button>
      </div>
    </div>

    <div class="label">CAPE</div>
    <div class="card box">
      <div class="muted">Click a cape to see it on the model. Mojang capes only change for real when you press Wear. The burger badge is Berger's own and only shows here, so other players keep seeing your Mojang cape.</div>
      <div class="capes">
        <button class="cape" class:on={shownCape === null} class:wearing={worn === null} onclick={() => pickCape(null)}>
          <span class="tile none" aria-hidden="true">–</span><span>No cape</span>{#if worn === null}<span class="tag">Wearing</span>{/if}
        </button>
        {#each profile?.capes ?? [] as c (c.id)}
          <button class="cape" class:on={shownCape === c.id} class:wearing={worn === c.id} onclick={() => pickCape(c.id)}>
            <span class="tile" aria-hidden="true" style={capePics[c.id] ? `background-image:url("${capePics[c.id]}")` : ''}></span><span>{c.alias || 'Cape'}</span>{#if worn === c.id}<span class="tag">Wearing</span>{/if}
          </button>
        {/each}
        <button class="cape" class:on={shownCape === 'badge'} onclick={() => pickCape('badge')}>
          <span class="tile" aria-hidden="true" style="background-image:url('{badgePic}')"></span><span>Burger badge</span><span class="tag">Berger only</span>
        </button>
      </div>
      {#if shownCape === 'badge'}
        <div class="colors" role="radiogroup" aria-label="Badge color">
          <span class="muted">Badge color</span>
          {#each badgeColors as c}<button class="chipc" role="radio" aria-checked={badgeBg === c} class:on={badgeBg === c} style="background:{c}" onclick={() => setBadgeBg(c)} aria-label="Badge color {c}"></button>{/each}
        </div>
      {/if}
      {#if capeChanged}
        <div class="acts"><button class="btn solid" disabled={busy} onclick={wear}>{trying ? 'Wear this cape' : 'Take cape off'}</button><button class="btn" onclick={() => pickCape(undefined)}>Cancel</button></div>
      {/if}
      {#if !profile?.capes?.length}<div class="muted">Capes you own from Mojang events, or that Mojang gives out, show up here too.</div>{/if}
    </div>
  {/if}
</section>

{#if over}<div class="overlay"><b>Drop to try this skin on</b></div>{/if}

<style>
  .box{padding:16px;display:flex;flex-direction:column;gap:12px}
  .show{display:flex;gap:24px;align-items:center;flex-wrap:wrap}
  .stage{width:260px;flex-shrink:0}
  .side{display:flex;flex-direction:column;gap:10px;align-items:flex-start;flex:1;min-width:220px}
  .arms,.acts{display:flex;gap:8px;align-items:center;flex-wrap:wrap}
  .name{width:100%;max-width:300px}
  .drop{display:flex;flex-direction:column;gap:2px;width:100%;max-width:340px;padding:18px 14px;border:1px dashed var(--line-strong);border-radius:var(--r-ctl)}
  .tiles{display:flex;gap:8px;flex-wrap:wrap}
  .sk{display:flex;flex-direction:column;align-items:center;gap:6px;width:104px;padding:10px 8px;background:none;border:1px solid var(--line);border-radius:var(--r-ctl);font-size:12px}
  .sk:hover{background:var(--bg-hover)}
  .sk.on{border-color:var(--text-1)}
  .sk .nm{max-width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .head{position:relative;width:40px;height:40px;image-rendering:pixelated;background-repeat:no-repeat;background-size:320px auto;background-position:-40px -40px;background-color:var(--line);border-radius:2px}
  .plus{width:40px;height:40px;display:flex;align-items:center;justify-content:center;font-size:24px;color:var(--text-2);border:1px dashed var(--line-strong);border-radius:2px}
  .capes{display:flex;gap:8px;flex-wrap:wrap}
  .cape{display:flex;flex-direction:column;align-items:center;gap:6px;width:104px;padding:10px 8px;background:none;border:1px solid var(--line);border-radius:var(--r-ctl);font-size:12px}
  .cape:hover{background:var(--bg-hover, var(--line))}
  .cape.on{border-color:var(--text-1)}
  .tile{width:30px;height:48px;image-rendering:pixelated;background-repeat:no-repeat;background-size:192px 96px;background-position:-3px -3px;background-color:var(--line);display:flex;align-items:center;justify-content:center}
  .tile.none{background-image:none}
  .tag{color:var(--mute);font-size:11px}
  .colors{display:flex;align-items:center;gap:8px}
  .chipc{width:24px;height:24px;border-radius:4px;padding:0;border:1px solid var(--line-strong)}
  .chipc.on{box-shadow:0 0 0 2px var(--bg-raised),0 0 0 3px var(--text-1)}
  .btn.bad{border-color:var(--bad);color:var(--bad)}
  .overlay{position:fixed;inset:0;left:240px;background:color-mix(in srgb,var(--bg-base) 88%,transparent);border:2px dashed var(--accent);display:flex;align-items:center;justify-content:center;font-size:18px;z-index:40;pointer-events:none}
</style>

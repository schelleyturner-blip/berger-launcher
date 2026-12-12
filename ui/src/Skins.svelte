<script>
  import { call, onDrop } from './lib.js'
  import { accounts, say } from './store.svelte.js'
  import Skin3D from './Skin3D.svelte'

  let { onaccount } = $props()

  let profile = $state(null)
  let skinPic = $state('') // the skin you wear now, as a picture the viewer can always draw
  let capePics = $state({}) // cape id to picture
  let pending = $state(null) // a skin file that was dropped: { path, data }
  let variant = $state('classic')
  let trying = $state(undefined) // undefined: no cape picked to try. null: trying no cape. string: trying that cape.
  let over = $state(false)
  let busy = $state(false)

  const active = $derived(accounts.list.find((a) => a.active) ?? accounts.list[0])
  const skin = $derived(profile?.skins?.find((s) => s.state === 'ACTIVE') ?? profile?.skins?.[0])
  const worn = $derived(profile?.capes?.find((c) => c.state === 'ACTIVE')?.id ?? null)
  const shownCape = $derived(trying === undefined ? worn : trying)
  const capeChanged = $derived(trying !== undefined && trying !== worn)

  // Mojang gives each picture as a web address. The backend turns it into data, so it always draws.
  async function pic(url) {
    try { return url ? await call('texture_data', { url }) : '' } catch { return '' }
  }
  async function load() {
    profile = null
    skinPic = ''
    capePics = {}
    trying = undefined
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

  async function upload() {
    busy = true
    try {
      await call('upload_skin', { account: active.id, path: pending.path, variant })
      pending = null
      say('Skin changed.')
      await load()
    } catch (e) { say(String(e), true) }
    busy = false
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
        try { pending = { path: f, data: await call('skin_file_data', { path: f }) } } catch (err) { say(String(err), true) }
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
          {#if pending}<Skin3D src={pending.data} cape={capePics[shownCape] ?? ''} slim={variant === 'slim'} />
          {:else if skinPic}<Skin3D src={skinPic} cape={capePics[shownCape] ?? ''} slim={skin?.variant === 'SLIM'} />
          {:else}<div class="muted" style="padding:120px 0;text-align:center">{profile ? 'Could not load your skin.' : 'Loading your skin'}</div>{/if}
        </div>
        <div class="side">
          {#if pending}
            <div style="font-weight:500">Trying a new skin</div>
            <div class="muted">This is only a preview. Your real skin does not change until you press the button.</div>
            <div class="arms"><span class="muted">Arms</span><select class="in" bind:value={variant} aria-label="Arm style"><option value="classic">Classic</option><option value="slim">Slim</option></select></div>
            <div class="acts"><button class="btn solid" disabled={busy} onclick={upload}>Wear this skin</button><button class="btn" onclick={() => (pending = null)}>Back to my skin</button></div>
          {:else}
            <div style="font-weight:500">{active.name}</div>
            <div class="muted">This is the skin you wear now{skin ? `, with ${skin.variant?.toLowerCase() || 'classic'} arms` : ''}. Drag the model to turn it.</div>
            <div class="drop"><b>Drop a skin here to try it on</b><span class="muted">A 64 by 64 .png. You see it in 3D first.</span></div>
          {/if}
        </div>
      </div>
    </div>

    <div class="label">CAPE</div>
    <div class="card box">
      {#if profile?.capes?.length}
        <div class="muted">Click a cape to see it on the model. It only changes for real when you press Wear.</div>
        <div class="capes">
          <button class="cape" class:on={shownCape === null} class:wearing={worn === null} onclick={() => (trying = null)}>
            <span class="tile none" aria-hidden="true">–</span><span>No cape</span>{#if worn === null}<span class="tag">Wearing</span>{/if}
          </button>
          {#each profile.capes as c (c.id)}
            <button class="cape" class:on={shownCape === c.id} class:wearing={worn === c.id} onclick={() => (trying = c.id)}>
              <span class="tile" aria-hidden="true" style={capePics[c.id] ? `background-image:url("${capePics[c.id]}")` : ''}></span><span>{c.alias || 'Cape'}</span>{#if worn === c.id}<span class="tag">Wearing</span>{/if}
            </button>
          {/each}
        </div>
        {#if capeChanged}
          <div class="acts"><button class="btn solid" disabled={busy} onclick={wear}>{trying ? 'Wear this cape' : 'Take cape off'}</button><button class="btn" onclick={() => (trying = undefined)}>Cancel</button></div>
        {/if}
      {:else}
        <div class="muted">This account has no capes. Capes you own from Mojang events, or that Mojang gives out, show up here.</div>
      {/if}
    </div>
  {/if}
</section>

{#if over}<div class="overlay"><b>Drop to try this skin on</b></div>{/if}

<style>
  .box{padding:16px;display:flex;flex-direction:column;gap:12px}
  .show{display:flex;gap:24px;align-items:center;flex-wrap:wrap}
  .stage{width:260px;flex-shrink:0}
  .side{display:flex;flex-direction:column;gap:10px;align-items:flex-start;flex:1;min-width:220px}
  .arms,.acts{display:flex;gap:8px;align-items:center}
  .drop{display:flex;flex-direction:column;gap:2px;width:100%;max-width:340px;padding:18px 14px;border:1px dashed var(--line-strong);border-radius:var(--r-ctl)}
  .capes{display:flex;gap:8px;flex-wrap:wrap}
  .cape{display:flex;flex-direction:column;align-items:center;gap:6px;width:104px;padding:10px 8px;background:none;border:1px solid var(--line);border-radius:var(--r-ctl);font-size:12px}
  .cape:hover{background:var(--bg-hover, var(--line))}
  .cape.on{border-color:var(--text-1)}
  .tile{width:30px;height:48px;image-rendering:pixelated;background-repeat:no-repeat;background-size:192px 96px;background-position:-3px -3px;background-color:var(--line);display:flex;align-items:center;justify-content:center;color:var(--mute)}
  .tile.none{background-image:none}
  .tag{color:var(--mute);font-size:11px}
  .overlay{position:fixed;inset:0;left:240px;background:color-mix(in srgb,var(--bg-base) 88%,transparent);border:2px dashed var(--accent);display:flex;align-items:center;justify-content:center;font-size:18px;z-index:40;pointer-events:none}
</style>

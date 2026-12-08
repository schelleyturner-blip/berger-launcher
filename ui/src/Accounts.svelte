<script>
  import { call, onDrop } from './lib.js'
  import { accounts, loadAccounts, say } from './store.svelte.js'
  import Skin3D from './Skin3D.svelte'

  let code = $state(null) // the device code while someone is signing in
  let profile = $state(null)
  let variant = $state('classic')
  let pending = $state(null) // a skin file that was dropped: { path, data }
  let over = $state(false)
  let timer
  const active = $derived(accounts.list.find((a) => a.active) ?? accounts.list[0])
  const skin = $derived(profile?.skins?.find((s) => s.state === 'ACTIVE') ?? profile?.skins?.[0])

  async function loadProfile() {
    profile = null
    if (!active) return
    try { profile = await call('skin_profile', { account: active.id }) } catch (e) { say(String(e), true) }
  }
  $effect(() => { active?.id; loadProfile() })

  async function start() {
    try {
      code = await call('sign_in_start')
      poll()
    } catch (e) { say(String(e), true) }
  }
  function poll() {
    clearTimeout(timer)
    timer = setTimeout(async () => {
      if (!code) return
      try {
        if (await call('sign_in_poll', { deviceCode: code.device_code })) {
          code = null
          await loadAccounts()
          say('Signed in.')
        } else poll()
      } catch (e) { code = null; say(String(e), true) }
    }, (code?.interval ?? 5) * 1000)
  }
  function cancel() { clearTimeout(timer); code = null }
  $effect(() => () => clearTimeout(timer))

  async function use(a) { await call('set_active_account', { id: a.id }); await loadAccounts() }
  async function remove(a) { await call('remove_account', { id: a.id }); await loadAccounts() }
  async function upload() {
    try { await call('upload_skin', { account: active.id, path: pending.path, variant }); pending = null; say('Skin uploaded.'); await loadProfile() } catch (e) { say(String(e), true) }
  }
  async function cape(id) {
    try { await call('set_cape', { account: active.id, cape: id }); await loadProfile() } catch (e) { say(String(e), true) }
  }

  // Drop a skin PNG anywhere on this screen to upload it.
  $effect(() => {
    let off
    onDrop(async (e) => {
      if (e.type === 'enter' || e.type === 'over') over = true
      else if (e.type === 'leave') over = false
      else if (e.type === 'drop') {
        over = false
        const f = e.paths?.find((p) => /\.png$/i.test(p))
        if (!f || !active) return say('Drop a skin as a .png file after signing in.', true)
        try { pending = { path: f, data: await call('skin_file_data', { path: f }) } } catch (err) { say(String(err), true) }
      }
    }).then((f) => (off = f))
    return () => off?.()
  })
</script>

<section class="page">
  <h1>Accounts</h1>

  {#if code}
    <div class="card box">
      <div style="font-weight:500">Finish signing in</div>
      <div class="muted">Open the Microsoft page and type this code. Berger notices when you are done.</div>
      <div class="mono big">{code.user_code}</div>
      <div style="display:flex;gap:8px">
        <button class="btn solid" onclick={() => call('open_url', { url: code.verification_uri })}>Open {new URL(code.verification_uri).host}</button>
        <button class="btn" onclick={() => navigator.clipboard?.writeText(code.user_code)}>Copy code</button>
        <button class="btn" onclick={cancel}>Cancel</button>
      </div>
    </div>
  {/if}

  {#if accounts.list.length === 0 && !code}
    <div class="card box">
      <div style="font-weight:500">Not signed in</div>
      <div class="muted">Sign in with the Microsoft account that owns Minecraft: Java Edition. Berger only stores the sign-in on this computer.</div>
      <div><button class="btn solid" onclick={start}>Sign in with Microsoft</button></div>
    </div>
  {:else if accounts.list.length}
    <div style="display:flex;flex-direction:column;gap:6px">
      {#each accounts.list as a (a.id)}
        <div class="card row">
          <div class="head" aria-hidden="true">{a.name[0]}</div>
          <div style="flex:1"><b>{a.name}</b> {#if a.id === active?.id}<span class="chip accent">Active</span>{/if}</div>
          {#if a.id !== active?.id}<button class="btn" onclick={() => use(a)}>Use</button>{/if}
          <button class="btn" onclick={() => remove(a)}>Sign out</button>
        </div>
      {/each}
    </div>
    {#if !code}<div><button class="btn" onclick={start}>Add another account</button></div>{/if}
  {/if}

  {#if active}
    <div class="label">SKIN AND CAPE</div>
    <div class="card box">
      <div class="show">
        <div style="width:240px;flex-shrink:0">
          {#if pending}<Skin3D src={pending.data} slim={variant === 'slim'} />
          {:else if skin?.url}<Skin3D src={skin.url} slim={skin.variant === 'SLIM'} />{/if}
        </div>
        <div style="display:flex;flex-direction:column;gap:10px;align-items:flex-start;flex:1">
          {#if pending}
            <div style="font-weight:500">Preview of the new skin</div>
            <div class="muted">Drag the model to turn it. Nothing changes until you upload.</div>
            <div style="display:flex;gap:10px;align-items:center">
              <span class="muted">Arms:</span>
              <select class="in" bind:value={variant} aria-label="Arm style"><option value="classic">Classic</option><option value="slim">Slim</option></select>
            </div>
            <div style="display:flex;gap:8px"><button class="btn solid" onclick={upload}>Upload this skin</button><button class="btn" onclick={() => (pending = null)}>Cancel</button></div>
          {:else}
            <div class="muted">Your current skin{skin ? ` (${skin.variant?.toLowerCase() || 'classic'} arms)` : ''}. Drag it to turn it.</div>
            <div class="muted">To change it, drop a 64 by 64 .png skin onto this window. You will see it in 3D first.</div>
          {/if}
        </div>
      </div>
      {#if profile?.capes?.length}
        <div style="display:flex;gap:8px;flex-wrap:wrap;align-items:center">
          <span class="muted">Cape:</span>
          <button class="btn" class:accent={!profile.capes.some((c) => c.state === 'ACTIVE')} onclick={() => cape(null)}>None</button>
          {#each profile.capes as c (c.id)}<button class="btn" class:accent={c.state === 'ACTIVE'} onclick={() => cape(c.id)}>{c.alias || 'Cape'}</button>{/each}
        </div>
      {/if}
    </div>
  {/if}
</section>

{#if over}<div class="overlay"><b>Drop to preview this skin</b></div>{/if}

<style>
  .box{padding:16px;display:flex;flex-direction:column;gap:12px}
  .big{font-size:34px;letter-spacing:.2em;font-weight:500;color:var(--text-1)}
  .row{display:flex;align-items:center;gap:14px;padding:10px 14px}
  .head{width:32px;height:32px;border-radius:4px;background:var(--line);display:flex;align-items:center;justify-content:center;font-weight:500;text-transform:uppercase}
  .show{display:flex;gap:20px;align-items:center}
  .overlay{position:fixed;inset:0;left:240px;background:color-mix(in srgb,var(--bg-base) 88%,transparent);border:2px dashed var(--accent);display:flex;align-items:center;justify-content:center;font-size:18px;z-index:40;pointer-events:none}
</style>

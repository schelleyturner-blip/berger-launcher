<script>
  import { call } from './lib.js'
  import { accounts, loadAccounts, say } from './store.svelte.js'

  let code = $state(null) // the device code while someone is signing in
  let timer
  const active = $derived(accounts.list.find((a) => a.active) ?? accounts.list[0])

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

  {#each accounts.list.filter((a) => a.needs_signin) as a (a.id)}
    {#if !code}
      <div class="card box" role="alert">
        <div style="font-weight:500">{a.name} needs to sign in again</div>
        <div class="muted">Microsoft did not accept the saved sign-in. This happens now and then, for example after a password change. Your packs and settings are fine. Microsoft will ask for your password again.</div>
        <div><button class="btn solid" onclick={start}>Sign in again</button></div>
      </div>
    {/if}
  {/each}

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
          <div style="flex:1"><b>{a.name}</b> {#if a.id === active?.id}<span class="chip accent">Active</span>{/if} {#if a.needs_signin}<span class="chip">Sign in again</span>{/if}</div>
          {#if a.id !== active?.id}<button class="btn" onclick={() => use(a)}>Use</button>{/if}
          <button class="btn" onclick={() => remove(a)}>Sign out</button>
        </div>
      {/each}
    </div>
    {#if !code}<div><button class="btn" onclick={start}>Add another account</button></div>{/if}
  {/if}

</section>

<style>
  .box{padding:16px;display:flex;flex-direction:column;gap:12px}
  .big{font-size:34px;letter-spacing:.2em;font-weight:500;color:var(--text-1)}
  .row{display:flex;align-items:center;gap:14px;padding:10px 14px}
  .head{width:32px;height:32px;border-radius:4px;background:var(--line);display:flex;align-items:center;justify-content:center;font-weight:500;text-transform:uppercase}
</style>

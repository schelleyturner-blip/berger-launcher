<script>
  import { call } from './lib.js'
  import { games, play } from './store.svelte.js'

  // The round play button at the bottom right. It starts the pack you played last and drops you into the world or server you were in.
  let { packs = [], onaccount, onopen } = $props()
  let jump = $state(null)
  let status = $state(null)

  async function load() {
    const j = (await call('jump_back').catch(() => null)) ?? null
    jump = j
    status = null
    if (j?.kind === 'server') status = (await call('server_status', { address: j.name }).catch(() => null)) ?? null
  }
  // Look again when a game starts or stops, and now and then so the server dot does not go stale.
  $effect(() => {
    void Object.keys(games.running).join(',')
    load()
    const t = setInterval(load, 90000)
    return () => clearInterval(t)
  })

  const pack = $derived(packs.find((p) => p.id === jump?.pack_id))
  const going = $derived(jump && games.running[jump.pack_id])
  const where = $derived(!jump ? '' : jump.kind === 'pack' ? jump.pack_name : `${jump.label} in ${jump.pack_name}`)
  const verb = $derived(jump?.kind === 'pack' ? 'Play' : 'Jump back in')
  const line = $derived(
    status === null ? '' : status.online ? `${status.players} of ${status.max} online, ${status.ms} ms` : `Not answering (${status.why})`
  )

  async function go() {
    if (!pack) return
    if (jump.kind === 'server' && status && !status.online) {
      // Joining will fail, but the game still starts, and the person may know the server is coming back.
      const { say } = await import('./store.svelte.js')
      say(`${jump.label} is not answering right now. Starting the game anyway.`)
    }
    await play(pack, onaccount, jump.kind === 'pack' ? null : { kind: jump.kind, name: jump.name })
  }
</script>

{#if jump && pack && !going}
  <div class="jump">
    <div class="tip" role="tooltip">
      <b>{verb}</b>
      <span>{where}</span>
      {#if line}<span class="st" class:bad={!status.online}><i class="dot" class:off={!status.online}></i>{line}</span>{/if}
    </div>
    <button class="fab" aria-label="{verb}: {where}{line ? '. ' + line : ''}" onclick={go}>
      <svg width="30" height="30" viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="3" stroke-linejoin="round" aria-hidden="true"><path d="M8.5 6.5v11L17 12z" /></svg>
      {#if status}<i class="pip" class:off={!status.online} aria-hidden="true"></i>{/if}
    </button>
  </div>
{/if}

<style>
  .jump{position:absolute;right:20px;bottom:20px;z-index:30;width:52px;height:52px}
  .fab{position:relative;width:52px;height:52px;border-radius:16px;border:0;display:flex;align-items:center;justify-content:center;background:var(--btn-primary-bg);color:var(--btn-primary-fg);box-shadow:0 4px 14px rgba(0,0,0,.35);cursor:pointer;transition:transform 120ms ease,box-shadow 120ms ease}
  .fab svg{display:block}
  .fab:hover,.fab:focus-visible{transform:scale(1.06);box-shadow:0 6px 18px rgba(0,0,0,.45)}
  .pip{position:absolute;right:-4px;top:-4px;width:12px;height:12px;border-radius:50%;background:#4ec36b;border:2px solid var(--bg-base)}
  .pip.off{background:#e0564a}
  .tip{position:absolute;right:62px;top:50%;margin-top:-30px;width:max-content;display:flex;flex-direction:column;gap:2px;padding:8px 12px;border-radius:8px;background:var(--bg-raised);border:1px solid var(--line);font-size:12px;max-width:260px;opacity:0;transform:translateX(6px);pointer-events:none;transition:opacity 120ms ease,transform 120ms ease}
  .tip b{font-size:12px}
  .tip span{color:var(--text-2);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .st{display:flex;align-items:center;gap:6px}
  .dot{display:inline-block;width:7px;height:7px;border-radius:50%;background:#4ec36b}
  .dot.off{background:#e0564a}
  .jump:hover .tip,.jump:focus-within .tip{opacity:1;transform:none}
  @media (prefers-reduced-motion:reduce){.fab,.tip{transition:none}}
</style>

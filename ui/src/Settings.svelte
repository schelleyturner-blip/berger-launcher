<script>
  import { call, applyAccent } from './lib.js'
  import { say, checkUpdates } from './store.svelte.js'
  import Toggle from './Toggle.svelte'
  import Memory from './Memory.svelte'
  import Jvm from './Jvm.svelte'
  import JavaPick from './JavaPick.svelte'

  const presets = ['#5eead4', '#34d399', '#a3e635', '#fde047', '#fbbf24', '#fb923c', '#f87171', '#f472b6', '#e879f9', '#c084fc', '#818cf8', '#60a5fa', '#38bdf8', '#22d3ee', '#f2f2f2', '#a8a29e']

  let cfg = $state(null)
  let sys = $state({ total_memory_mb: 16384, data_dir: '', os: '' })
  let timer
  let renotify = false

  async function load() {
    cfg = await call('get_settings')
    sys = await call('system_info')
  }
  load()

  // Hardware: scanned here, or type your own numbers to see what a computer like that suits.
  let hw = $state(null)
  let tiers = $state([])
  async function scan() {
    hw = await call('hardware_scan')
    await retier()
  }
  async function retier() { tiers = (await call('hardware_tiers', { ramMb: Math.round(+hw.ram_mb || 0), cores: Math.round(+hw.cores || 1) })) ?? [] }

  // Every change saves itself half a second after the last one.
  function set(patch) {
    Object.assign(cfg, patch)
    if ('accent' in patch) applyAccent(cfg.accent)
    if ('notify_mods' in patch || 'check_updates' in patch) renotify = true
    clearTimeout(timer)
    timer = setTimeout(async () => {
      try {
        const clean = { ...$state.snapshot(cfg), width: Math.max(320, Math.round(cfg.width || 1280)), height: Math.max(240, Math.round(cfg.height || 720)), max_downloads: Math.min(32, Math.max(1, Math.round(cfg.max_downloads || 8))) }
        await call('save_settings', { settings: clean })
        if (renotify) { renotify = false; checkUpdates() }
      } catch (e) { say(String(e), true) }
    }, 500)
  }
</script>

<section class="page">
  <h1>Settings</h1>
  {#if cfg}
    <div class="card sec">
      <h2>Appearance</h2>
      <div class="field">
        <div><div class="name">Accent color</div><div class="hint">Used for buttons, progress and highlights.</div></div>
        <div class="ctl swatches">
          {#each presets as c}
            <button class="sw" class:on={cfg.accent === c} style="background:{c}" aria-label="Accent {c}" onclick={() => set({ accent: c })}></button>
          {/each}
          <input type="color" value={cfg.accent} oninput={(e) => set({ accent: e.currentTarget.value })} aria-label="Pick any color" />
        </div>
      </div>
    </div>

    <div class="card sec">
      <h2>Performance</h2>
      <div class="field">
        <div><div class="name">Memory</div><div class="hint">Default for every pack. A pack can use its own. Modded packs run well on 4 to 8 GB, and more than they need can make pauses longer.</div></div>
        <Memory value={cfg.memory_mb} total={sys.total_memory_mb} onchange={(v) => set({ memory_mb: v })} />
      </div>
      <div class="field">
        <div><div class="name">Java flags</div><div class="hint">How Java collects garbage. Affects stutter more than raw speed.</div></div>
        <Jvm preset={cfg.jvm_preset} args={cfg.jvm_args} onchange={(v) => set({ jvm_preset: v.preset, jvm_args: v.args })} />
      </div>
      <div class="field">
        <div><div class="name">Java installation</div><div class="hint">Automatic downloads the Java that Mojang ships for each Minecraft version (Java 21 for 1.20.5 and newer).</div></div>
        <JavaPick value={cfg.java_path} onchange={(v) => set({ java_path: v })} />
      </div>
      <div class="field">
        <div><div class="name">Downloads at once</div><div class="hint">Lower it if your connection struggles. 8 is a good balance.</div></div>
        <input class="in num" type="number" min="1" max="32" value={cfg.max_downloads} onchange={(e) => set({ max_downloads: +e.currentTarget.value })} aria-label="Downloads at once" />
      </div>
    </div>

    <div class="card sec">
      <h2>Your computer</h2>
      <div class="field">
        <div><div class="name">Hardware check</div><div class="hint">Reads your CPU and memory on this computer to suggest a pack size. Nothing is sent anywhere.</div></div>
        <button class="btn" onclick={scan}>{hw ? 'Scan again' : 'Scan this computer'}</button>
      </div>
      {#if hw}
        <div class="field col">
          <div class="hint mono">{hw.cpu || 'Unknown CPU'} · {hw.os}</div>
          <div class="ctl"><input class="in num" type="number" min="1" value={hw.cores} onchange={(e) => { hw.cores = +e.currentTarget.value; retier() }} aria-label="CPU cores" /> cores
            <input class="in num" type="number" min="1024" step="1024" value={hw.ram_mb} onchange={(e) => { hw.ram_mb = +e.currentTarget.value; retier() }} aria-label="Memory in MB" /> MB memory</div>
          <div class="tiers">
            {#each tiers as t}
              <div class="card tier" class:no={!t.fits}>
                <div style="display:flex;justify-content:space-between"><b>{t.name}</b><span class="chip" class:accent={t.fits}>{t.fits ? 'Suits it' : 'Too big'}</span></div>
                <div class="hint">{t.about}</div>
                <div class="mono muted" style="font-size:12px">{(t.memory_mb / 1024).toFixed(0)} GB memory · {t.render_distance} chunks</div>
                {#if t.fits}<button class="btn" onclick={() => set({ memory_mb: t.memory_mb })}>Use {(t.memory_mb / 1024).toFixed(0)} GB as default</button>{/if}
              </div>
            {/each}
          </div>
        </div>
      {/if}
    </div>

    <div class="card sec">
      <h2>Game window</h2>
      <div class="field">
        <div><div class="name">Window size</div><div class="hint">Size of the game window when it opens.</div></div>
        <div class="ctl">
          <input class="in num" type="number" value={cfg.width} onchange={(e) => set({ width: +e.currentTarget.value })} aria-label="Width" /> x
          <input class="in num" type="number" value={cfg.height} onchange={(e) => set({ height: +e.currentTarget.value })} aria-label="Height" />
        </div>
      </div>
      <div class="field">
        <div class="name">Start fullscreen</div>
        <Toggle on={cfg.fullscreen} label="Start fullscreen" onchange={(v) => set({ fullscreen: v })} />
      </div>
      <div class="field">
        <div><div class="name">After the game starts</div><div class="hint">What Berger does while you play.</div></div>
        <select class="in" value={cfg.after_launch} onchange={(e) => set({ after_launch: e.currentTarget.value })} aria-label="After the game starts">
          <option value="keep">Stay open</option><option value="minimize">Minimize</option><option value="close">Close</option>
        </select>
      </div>
      <div class="field">
        <div><div class="name">Show game console</div><div class="hint">Open the game's log output in a window.</div></div>
        <Toggle on={cfg.show_console} label="Show game console" onchange={(v) => set({ show_console: v })} />
      </div>
    </div>

    <div class="card sec">
      <h2>Launch hooks</h2>
      <div class="field col"><div><div class="name">Before launch</div><div class="hint">Runs before the game starts.</div></div>
        <input class="in wide" value={cfg.pre_launch} oninput={(e) => set({ pre_launch: e.currentTarget.value })} aria-label="Before launch command" /></div>
      <div class="field col"><div><div class="name">Wrapper</div><div class="hint">A command the game start line is passed to, like a performance tool.</div></div>
        <input class="in wide" value={cfg.wrapper} oninput={(e) => set({ wrapper: e.currentTarget.value })} aria-label="Wrapper command" /></div>
      <div class="field col"><div><div class="name">After exit</div><div class="hint">Runs when the game closes.</div></div>
        <input class="in wide" value={cfg.post_exit} oninput={(e) => set({ post_exit: e.currentTarget.value })} aria-label="After exit command" /></div>
      <div class="field col"><div><div class="name">Environment variables</div><div class="hint">One per line, like KEY=value.</div></div>
        <textarea class="in" value={cfg.env} oninput={(e) => set({ env: e.currentTarget.value })} aria-label="Environment variables"></textarea></div>
    </div>

    <div class="card sec">
      <h2>Notifications</h2>
      <div class="field">
        <div><div class="name">Mod updates</div><div class="hint">Tell me when mods in my packs have updates. Berger checks Modrinth when it starts, then every few hours. A pack can opt out in its own Settings tab.</div></div>
        <Toggle on={cfg.notify_mods} label="Tell me about mod updates" onchange={(v) => set({ notify_mods: v })} />
      </div>
      <div class="field">
        <div><div class="name">New Berger versions</div><div class="hint">Tell me when a newer Berger Launcher is released on GitHub. Nothing about you is sent.</div></div>
        <Toggle on={cfg.check_updates} label="Tell me about new Berger versions" onchange={(v) => set({ check_updates: v })} />
      </div>
    </div>

    <div class="card sec">
      <h2>Launcher</h2>
      <div class="field">
        <div><div class="name">Data folder</div><div class="hint mono">{sys.data_dir}</div></div>
        <button class="btn" onclick={() => call('open_folder', {})}>Open folder</button>
      </div>
      <div class="field">
        <div><div class="name">Microsoft app ID</div><div class="hint">Sign-in needs an app registered at Azure and approved by Mojang. Paste its Application (client) ID here. Berger never borrows another launcher's ID.</div></div>
        <input class="in" style="width:280px" placeholder="00000000-0000-0000-0000-000000000000" value={cfg.client_id} oninput={(e) => set({ client_id: e.currentTarget.value.trim() })} aria-label="Microsoft app ID" />
      </div>
      <div class="field">
        <div><div class="name">Show snapshots</div><div class="hint">Adds snapshots and pre-releases to the version list when you make a pack.</div></div>
        <Toggle on={cfg.show_snapshots} label="Show snapshots" onchange={(v) => set({ show_snapshots: v })} />
      </div>
      <div class="field">
        <div><div class="name">Hide CurseForge</div><div class="hint">CurseForge support is not in yet. When it is, this keeps Browse to Modrinth only.</div></div>
        <Toggle on={cfg.hide_curseforge} label="Hide CurseForge" onchange={(v) => set({ hide_curseforge: v })} />
      </div>
      <div class="field">
        <div><div class="name">Backups to keep</div><div class="hint">Per pack. Berger saves one before it changes your mods, and deletes the oldest past this number.</div></div>
        <input class="in num" type="number" min="1" max="100" value={cfg.max_backups} onchange={(e) => set({ max_backups: Math.min(100, Math.max(1, Math.round(+e.currentTarget.value || 10))) })} aria-label="Backups to keep" />
      </div>
      <div class="field">
        <div><div class="name">Send crash reports</div><div class="hint">Off by default. Nothing is sent yet, even when this is on. It only records your choice for when reports exist.</div></div>
        <Toggle on={cfg.crash_reports} label="Send crash reports" onchange={(v) => set({ crash_reports: v })} />
      </div>
      <div class="field col">
        <div class="hint">Berger Launcher 0.1.0 · GPL-3.0 · No ads, no tracking. Not an official Minecraft product, and not approved by or associated with Mojang or Microsoft.</div>
      </div>
    </div>
  {/if}
</section>

<style>
  .swatches{flex-wrap:wrap;justify-content:flex-end;max-width:360px;gap:8px}
  .sw{width:22px;height:22px;border-radius:5px;border:2px solid transparent}
  .sw.on{border-color:var(--text)}
  input[type=color]{width:34px;height:24px;padding:0;border:1px solid var(--line2);border-radius:5px;background:none}
  .field.col{flex-direction:column;align-items:stretch;gap:8px}
  .wide{width:100%}
  .tiers{display:grid;grid-template-columns:repeat(auto-fit,minmax(200px,1fr));gap:10px}
  .tier{padding:12px;display:flex;flex-direction:column;gap:6px}
  .tier.no{opacity:.5}
</style>

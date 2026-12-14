<script>
  import { setWall, redrawWall } from './wall.js'
  import { call, swatch, applyAccent, applyTheme, applyColors, applyMotion, accents, themeModes, colorGroups, resolveTheme } from './lib.js'
  import { say, checkUpdates, setBar, prefs, ui, notes } from './store.svelte.js'
  import Toggle from './Toggle.svelte'
  import DataFolder from './DataFolder.svelte'
  import Reset from './Reset.svelte'
  const roman = ['I', 'II', 'III', 'IV', 'V']
  import Memory from './Memory.svelte'
  import Jvm from './Jvm.svelte'
  import JavaPick from './JavaPick.svelte'

  const sections = ['Appearance', 'Background', 'Customize', 'Performance', 'Your computer', 'Game window', 'Launch hooks', 'Sharing', 'Developer', 'Jar Audit', 'Notifications', 'Launcher']
  let section = $state('Appearance')
  // Customize colors: one set for light, one for dark. Start on the mode you are using now.
  let colorMode = $state(resolveTheme(prefs.theme))
  const colorKey = $derived(colorMode === 'dark' ? 'colors_dark' : 'colors_light')
  const colorOf = (k, dflt) => cfg?.[colorKey]?.[k] ?? dflt[colorMode]
  const changed = $derived(Object.keys(cfg?.[colorKey] ?? {}).length)
  function setColor(k, v) { set({ [colorKey]: { ...cfg[colorKey], [k]: v } }) }
  function resetColor(k) { const c = { ...cfg[colorKey] }; delete c[k]; set({ [colorKey]: c }) }
  function resetColors() { set({ [colorKey]: {} }) }
  $effect(() => { setBar('settings', {}) })

  let cfg = $state(null)
  // The kept background picture, as a data URL.
  let picture = $state(null)
  async function loadPicture() { picture = (await call('wallpaper_data').catch(() => null)) ?? null }
  async function choosePicture() {
    try {
      const path = await call('pick_wallpaper_file')
      if (!path) return
      picture = await call('set_wallpaper', { path })
      set({ bg_kind: 'picture' })
    } catch (e) { say(String(e), true) }
  }
  async function removePicture() {
    await call('clear_wallpaper').catch(() => null)
    picture = null
    set({ bg_kind: 'solid' })
  }
  const kinds = [['stars', 'Constellations'], ['solid', 'Solid'], ['gradient', 'Pixel gradient'], ['picture', 'Your picture']]
  const wallStyles = [['dithered', 'Dithered'], ['straight', 'Straight bands'], ['diagonal', 'Diagonal bands']]
  const wallPx = [['chunky', 'Chunky'], ['medium', 'Medium'], ['fine', 'Fine']]
  let defaults = $state(null)
  let sys = $state({ total_memory_mb: 16384, data_dir: '', os: '' })
  // The bell already knows if a newer Berger is out. Reuse it instead of asking twice.
  const newer = $derived(notes.items.find((i) => i.kind === 'app') ? { version: notes.items.find((i) => i.kind === 'app').key.slice(4) } : null)
  let timer
  let renotify = false

  async function load() {
    cfg = await call('get_settings')
    defaults = await call('default_settings').catch(() => null)
    sys = await call('system_info')
  }
  load()
  loadPicture()

  // Hardware: scanned here, or type your own numbers to see what a computer like that suits.
  let hw = $state(null)
  let tiers = $state([])
  async function scan() {
    hw = await call('hardware_scan')
    await retier()
  }
  async function retier() { tiers = (await call('hardware_tiers', { ramMb: Math.round(+hw.ram_mb || 0), cores: Math.round(+hw.cores || 1) })) ?? [] }

  let discordOk = $state(null)
  call('discord_available').then((v) => (discordOk = v)).catch(() => {})

  // Every change saves itself half a second after the last one.
  function set(patch) {
    Object.assign(cfg, patch)
    if ('accent' in patch) { prefs.accent = cfg.accent; applyAccent(cfg.accent) }
    if ('theme' in patch) { prefs.theme = cfg.theme; applyTheme(cfg.theme) }
    if ('colors_light' in patch || 'colors_dark' in patch) applyColors(cfg.colors_light, cfg.colors_dark)
    if ('animations' in patch) applyMotion(cfg.animations)
    if ('bg_kind' in patch) prefs.bg = cfg.bg_kind
    if ('bg_star_density' in patch) prefs.starDensity = cfg.bg_star_density
    if ('bg_const_density' in patch) prefs.constDensity = cfg.bg_const_density
    if ('mascot_hats' in patch) prefs.hats = cfg.mascot_hats
    if ('ui_sounds' in patch) prefs.sounds = cfg.ui_sounds
    if (Object.keys(patch).some((k) => k.startsWith('bg_'))) setWall(cfg, picture)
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
  <div class="two">
    <nav class="snav" aria-label="Settings sections">
      {#each sections as n}<button class:on={section === n} aria-current={section === n ? 'page' : undefined} onclick={() => (section = n)}>{n}</button>{/each}
    </nav>
    <div class="pane">
    {#if section === 'Appearance'}
    <div class="card sec">
      <h2>Appearance</h2>
      <div class="field">
        <div><div class="name">Theme<Reset label="theme" keys={['theme']} {cfg} {defaults} onreset={set} /></div><div class="hint">Paper is the light theme and Charcoal is the dark one. System follows your computer.</div></div>
        <div class="seg2" role="radiogroup" aria-label="Theme mode">
          {#each themeModes as [k, t]}<button role="radio" aria-checked={cfg.theme === k} class:on={cfg.theme === k} onclick={() => set({ theme: k })}>{t}</button>{/each}
        </div>
      </div>
      <div class="field col">
        <div><div class="name">Accent<Reset label="accent" keys={['accent']} {cfg} {defaults} onreset={set} /></div><div class="hint">Shows on focus rings, selected items and progress bars. Play and the main buttons stay cream.</div></div>
        <div class="swatches" role="radiogroup" aria-label="Accent color">
          {#each accents as [k, t]}
            <button class="sw" role="radio" aria-checked={cfg.accent === k} class:on={cfg.accent === k} data-accent={k} onclick={() => set({ accent: k })} title={t} aria-label={t}>
              <i style="background:{swatch(k)}"></i><span>{t}</span>
            </button>
          {/each}
          <label class="sw custom" class:on={cfg.accent.startsWith('#')} title="Pick any color">
            <input type="color" value={cfg.accent.startsWith('#') ? cfg.accent : '#4e4c47'} oninput={(e) => set({ accent: e.currentTarget.value })} aria-label="Custom accent color" /><span>Custom</span>
          </label>
        </div>
      </div>
      <div class="field">
        <div><div class="name">Seasonal mascot hats<Reset label="seasonal mascot hats" keys={['mascot_hats']} {cfg} {defaults} onreset={set} /></div><div class="hint">The mascot wears a hat for the time of year: a Santa hat in winter, flowers in spring, a straw hat in summer, a pumpkin in autumn. Right click the mascot on Home for a quick switch.</div></div>
        <Toggle on={cfg.mascot_hats} label="Seasonal mascot hats" onchange={(v) => set({ mascot_hats: v })} />
      </div>
      <div class="field">
        <div><div class="name">Interface sounds<Reset label="interface sounds" keys={['ui_sounds']} {cfg} {defaults} onreset={set} /></div><div class="hint">Tiny, quiet clicks when you press buttons and switches. They are made on the spot, so nothing is downloaded.</div></div>
        <Toggle on={cfg.ui_sounds} label="Interface sounds" onchange={(v) => set({ ui_sounds: v })} />
      </div>
      <div class="field">
        <div><div class="name">Animations<Reset label="animations" keys={['animations']} {cfg} {defaults} onreset={set} /></div><div class="hint">Small fades and slides when screens, menus and search open. Turn off for none at all.</div></div>
        <Toggle on={cfg.animations} label="Animations" onchange={(v) => set({ animations: v })} />
      </div>
      <div class="field">
        <div><div class="name">Ping servers during upgrade preview<Reset label="ping servers during upgrade preview" keys={['ping_servers']} {cfg} {defaults} onreset={set} /></div><div class="hint">The upgrade preview checks which of your saved servers answer, to say whether they match the new version. Only servers you saved are contacted.</div></div>
        <Toggle on={cfg.ping_servers} label="Ping servers during upgrade preview" onchange={(v) => set({ ping_servers: v })} />
      </div>
    </div>
    {/if}

    {#if section === 'Background'}
    <div class="card sec">
      <h2>Background</h2>
      <div class="field col">
        <div><div class="name">Look<Reset label="background" keys={['bg_kind', 'bg_style', 'bg_pixel', 'bg_contrast', 'bg_veil', 'bg_pixelate', 'bg_star_density', 'bg_const_density']} {cfg} {defaults} onreset={set} /></div><div class="hint">Behind the main part of the window. The top bar and the side bar stay solid, and cards stay solid on top of it.</div></div>
        <div class="seg2" role="radiogroup" aria-label="Background look">
          {#each kinds as [k, t]}<button role="radio" aria-checked={cfg.bg_kind === k} class:on={cfg.bg_kind === k} onclick={() => set({ bg_kind: k })}>{t}</button>{/each}
        </div>
        <div class="wallprev" class:solid={cfg.bg_kind === 'solid' || cfg.bg_kind === 'stars' || (cfg.bg_kind === 'picture' && !picture)} aria-hidden="true">
          <div class="pc"></div><div class="pc s"></div>
        </div>
      </div>
      {#if cfg.bg_kind === 'stars'}<div class="muted" style="font-size:13px">Faint old constellations behind the page. The sky is laid out again every time you open Berger, with different constellations in different places. Cards sit solid on top, so the stars only show in the gaps. Keep an eye out for a winged horse.</div>{/if}
      {#if cfg.bg_kind === 'stars'}
        {#each [['bg_star_density', 'Lone stars', 'How many small stars are scattered around. III is the classic sky.'], ['bg_const_density', 'Constellations', 'How many constellations there are. The winged horse is just as rare at every density.']] as [key, name, hint]}
          <div class="field">
            <div><div class="name">{name}<Reset label={name.toLowerCase()} keys={[key]} {cfg} {defaults} onreset={set} /></div><div class="hint">{hint}</div></div>
            <div class="dens">
              <input type="range" min="1" max="5" step="1" value={cfg[key]} aria-label="{name} density" aria-valuetext={roman[cfg[key] - 1]} oninput={(e) => set({ [key]: +e.currentTarget.value })} />
              <div class="ticks" aria-hidden="true">{#each roman as r, n}<span class:on={cfg[key] === n + 1}>{r}</span>{/each}</div>
            </div>
          </div>
        {/each}
      {/if}
      {#if cfg.bg_kind === 'gradient'}
        <div class="field">
          <div><div class="name">Style</div><div class="hint">Dithered scatters the pixels for a soft fade. Bands are clean stripes.</div></div>
          <div class="seg2" role="radiogroup" aria-label="Gradient style">
            {#each wallStyles as [k, t]}<button role="radio" aria-checked={cfg.bg_style === k} class:on={cfg.bg_style === k} onclick={() => set({ bg_style: k })}>{t}</button>{/each}
          </div>
        </div>
        <div class="field">
          <div><div class="name">Pixel size</div><div class="hint">Chunky shows big squares. Fine looks almost smooth.</div></div>
          <div class="seg2" role="radiogroup" aria-label="Pixel size">
            {#each wallPx as [k, t]}<button role="radio" aria-checked={cfg.bg_pixel === k} class:on={cfg.bg_pixel === k} onclick={() => set({ bg_pixel: k })}>{t}</button>{/each}
          </div>
        </div>
        <div class="field">
          <div><div class="name">Contrast</div><div class="hint">How far the gradient stands out from the plain color. Low is quiet.</div></div>
          <div class="ctl"><input type="range" min="30" max="200" step="5" value={cfg.bg_contrast} oninput={(e) => set({ bg_contrast: +e.currentTarget.value })} aria-label="Gradient contrast" /><span class="mono hex tnum">{cfg.bg_contrast}</span></div>
        </div>
      {/if}
      {#if cfg.bg_kind === 'picture'}
        <div class="field">
          <div><div class="name">Picture</div><div class="hint">PNG, JPG or WebP. Berger keeps its own smaller copy, so you can move or delete the original.</div></div>
          <div class="ctl">
            <button class="btn primary" onclick={choosePicture}>{picture ? 'Change picture' : 'Choose a picture'}</button>
            {#if picture}<button class="btn" onclick={removePicture}>Remove</button>{/if}
          </div>
        </div>
        <div class="field">
          <div><div class="name">Readability veil</div><div class="hint">A dark layer over the picture so text stays easy to read.</div></div>
          <div class="ctl"><input type="range" min="0" max="90" step="5" value={cfg.bg_veil} oninput={(e) => set({ bg_veil: +e.currentTarget.value })} aria-label="Readability veil" /><span class="mono hex tnum">{cfg.bg_veil}%</span></div>
        </div>
        <div class="field">
          <div><div class="name">Pixelate it</div><div class="hint">Turns the picture into big pixels, in the pixel size below.</div></div>
          <Toggle on={cfg.bg_pixelate} label="Pixelate the picture" onchange={(v) => set({ bg_pixelate: v })} />
        </div>
        {#if cfg.bg_pixelate}
          <div class="field">
            <div><div class="name">Pixel size</div></div>
            <div class="seg2" role="radiogroup" aria-label="Pixel size">
              {#each wallPx as [k, t]}<button role="radio" aria-checked={cfg.bg_pixel === k} class:on={cfg.bg_pixel === k} onclick={() => set({ bg_pixel: k })}>{t}</button>{/each}
            </div>
          </div>
        {/if}
      {/if}
    </div>
    {/if}

    {#if section === 'Customize'}
    <div class="card sec">
      <h2>Customize colors</h2>
      <div class="field">
        <div><div class="name">Editing</div><div class="hint">Light and dark each keep their own colors. Only the ones you change are saved. The accent color has its own picker under Appearance.</div></div>
        <div class="seg2" role="radiogroup" aria-label="Which mode to edit">
          <button role="radio" aria-checked={colorMode === 'light'} class:on={colorMode === 'light'} onclick={() => (colorMode = 'light')}>Light</button>
          <button role="radio" aria-checked={colorMode === 'dark'} class:on={colorMode === 'dark'} onclick={() => (colorMode = 'dark')}>Dark</button>
        </div>
      </div>
      {#each colorGroups as g}
        <h2 style="margin-top:12px">{g.title}</h2>
        {#each g.items as [k, name, note, dflt]}
          {@const v = colorOf(k, dflt)}
          {@const custom = !!cfg[colorKey]?.[k]}
          <div class="field">
            <div><div class="name">{name}{#if custom}<button class="rs" onclick={() => resetColor(k)} aria-label="Reset {name} to the default">Reset</button>{/if}</div><div class="hint">{note}</div></div>
            <div class="ctl">
              <span class="mono hex">{v.toUpperCase()}</span>
              <label class="well" style="background:{v}"><input type="color" value={v} oninput={(e) => setColor(k, e.currentTarget.value)} aria-label="{name} color" /></label>
            </div>
          </div>
        {/each}
      {/each}
      <div class="field">
        <div><div class="name">Start over</div><div class="hint">Puts every {colorMode} color back to the original. {colorMode === 'dark' ? 'Light' : 'Dark'} is not touched.</div></div>
        <button class="btn" disabled={!changed} onclick={resetColors}>Reset {colorMode} colors</button>
      </div>
    </div>
    {/if}

    {#if section === 'Performance'}
    <div class="card sec">
      <h2>Performance</h2>
      <div class="field">
        <div><div class="name">Memory<Reset label="memory" keys={['memory_mb']} {cfg} {defaults} onreset={set} /></div><div class="hint">Default for every pack. A pack can use its own. Modded packs run well on 4 to 8 GB, and more than they need can make pauses longer.</div></div>
        <Memory value={cfg.memory_mb} total={sys.total_memory_mb} onchange={(v) => set({ memory_mb: v })} />
      </div>
      <div class="field">
        <div><div class="name">Java flags<Reset label="java flags" keys={['jvm_preset', 'jvm_args']} {cfg} {defaults} onreset={set} /></div><div class="hint">How Java collects garbage. Affects stutter more than raw speed.</div></div>
        <Jvm preset={cfg.jvm_preset} args={cfg.jvm_args} onchange={(v) => set({ jvm_preset: v.preset, jvm_args: v.args })} />
      </div>
      <div class="field">
        <div><div class="name">Java installation<Reset label="java installation" keys={['java_path']} {cfg} {defaults} onreset={set} /></div><div class="hint">Automatic downloads the Java that Mojang ships for each Minecraft version (Java 21 for 1.20.5 and newer).</div></div>
        <JavaPick value={cfg.java_path} onchange={(v) => set({ java_path: v })} />
      </div>
      <div class="field">
        <div><div class="name">Downloads at once<Reset label="downloads at once" keys={['max_downloads']} {cfg} {defaults} onreset={set} /></div><div class="hint">Lower it if your connection struggles. 8 is a good balance.</div></div>
        <input class="in num" type="number" min="1" max="32" value={cfg.max_downloads} onchange={(e) => set({ max_downloads: +e.currentTarget.value })} aria-label="Downloads at once" />
      </div>
    </div>
    {/if}

    {#if section === 'Your computer'}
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
    {/if}

    {#if section === 'Game window'}
    <div class="card sec">
      <h2>Game window</h2>
      <div class="field">
        <div><div class="name">Window size<Reset label="window size" keys={['width', 'height']} {cfg} {defaults} onreset={set} /></div><div class="hint">Size of the game window when it opens.</div></div>
        <div class="ctl">
          <input class="in num" type="number" value={cfg.width} onchange={(e) => set({ width: +e.currentTarget.value })} aria-label="Width" /> x
          <input class="in num" type="number" value={cfg.height} onchange={(e) => set({ height: +e.currentTarget.value })} aria-label="Height" />
        </div>
      </div>
      <div class="field">
        <div class="name">Start fullscreen<Reset label="start fullscreen" keys={['fullscreen']} {cfg} {defaults} onreset={set} /></div>
        <Toggle on={cfg.fullscreen} label="Start fullscreen" onchange={(v) => set({ fullscreen: v })} />
      </div>
      <div class="field">
        <div><div class="name">After the game starts<Reset label="after the game starts" keys={['after_launch']} {cfg} {defaults} onreset={set} /></div><div class="hint">What Berger does while you play.</div></div>
        <select class="in" value={cfg.after_launch} onchange={(e) => set({ after_launch: e.currentTarget.value })} aria-label="After the game starts">
          <option value="keep">Stay open</option><option value="minimize">Minimize</option><option value="close">Close</option>
        </select>
      </div>
      <div class="field">
        <div><div class="name">Show game console<Reset label="show game console" keys={['show_console']} {cfg} {defaults} onreset={set} /></div><div class="hint">Open the game's log output in a window.</div></div>
        <Toggle on={cfg.show_console} label="Show game console" onchange={(v) => set({ show_console: v })} />
      </div>
    </div>
    {/if}

    {#if section === 'Launch hooks'}
    <div class="card sec">
      <h2>Launch hooks</h2>
      <div class="field col"><div><div class="name">Before launch<Reset label="before launch" keys={['pre_launch']} {cfg} {defaults} onreset={set} /></div><div class="hint">Runs before the game starts.</div></div>
        <input class="in wide" value={cfg.pre_launch} oninput={(e) => set({ pre_launch: e.currentTarget.value })} aria-label="Before launch command" /></div>
      <div class="field col"><div><div class="name">Wrapper<Reset label="wrapper" keys={['wrapper']} {cfg} {defaults} onreset={set} /></div><div class="hint">A command the game start line is passed to, like a performance tool.</div></div>
        <input class="in wide" value={cfg.wrapper} oninput={(e) => set({ wrapper: e.currentTarget.value })} aria-label="Wrapper command" /></div>
      <div class="field col"><div><div class="name">After exit<Reset label="after exit" keys={['post_exit']} {cfg} {defaults} onreset={set} /></div><div class="hint">Runs when the game closes.</div></div>
        <input class="in wide" value={cfg.post_exit} oninput={(e) => set({ post_exit: e.currentTarget.value })} aria-label="After exit command" /></div>
      <div class="field col"><div><div class="name">Environment variables<Reset label="environment variables" keys={['env']} {cfg} {defaults} onreset={set} /></div><div class="hint">One per line, like KEY=value.</div></div>
        <textarea class="in" value={cfg.env} oninput={(e) => set({ env: e.currentTarget.value })} aria-label="Environment variables"></textarea></div>
    </div>
    {/if}

    {#if section === 'Sharing'}
    <div class="card sec">
      <h2>Sharing between packs</h2>
      <div class="hint" style="padding:0 0 4px">All of these are off until you turn them on. When on, a pack takes the shared copy as it starts and gives back what you changed when it closes. The pack you played last wins. A pack can opt out in its own Settings tab.</div>
      <div class="field">
        <div><div class="name">Game options<Reset label="game options" keys={['sync_options']} {cfg} {defaults} onreset={set} /></div><div class="hint">Video, controls, sound and the rest of the options screen. A pack only takes options it already knows, so a new Minecraft version is never fed settings it does not understand.</div></div>
        <Toggle on={cfg.sync_options} label="Share game options" onchange={(v) => set({ sync_options: v })} />
      </div>
      <div class="field">
        <div><div class="name">Server list<Reset label="server list" keys={['sync_servers']} {cfg} {defaults} onreset={set} /></div><div class="hint">The servers you saved, the same in every pack.</div></div>
        <Toggle on={cfg.sync_servers} label="Share the server list" onchange={(v) => set({ sync_servers: v })} />
      </div>
      <div class="field">
        <div><div class="name">Resource packs<Reset label="resource packs" keys={['sync_resourcepacks']} {cfg} {defaults} onreset={set} /></div><div class="hint">Which resource packs are switched on, and in what order. A pack is only switched on in a pack that has its file.</div></div>
        <Toggle on={cfg.sync_resourcepacks} label="Share resource pack choices" onchange={(v) => set({ sync_resourcepacks: v })} />
      </div>
      <h2 style="margin-top:12px">Packs from friends</h2>
      <div class="field">
        <div><div class="name">Keep my own tweaks on update<Reset label="keep my own tweaks" keys={['keep_tweaks']} {cfg} {defaults} onreset={set} /></div><div class="hint">When a friend's pack updates, keep mods you added, mods you removed and mods you turned off. Off means your pack becomes exactly like theirs. Berger always makes a backup first and shows every change before it happens.</div></div>
        <Toggle on={cfg.keep_tweaks} label="Keep my own tweaks on update" onchange={(v) => set({ keep_tweaks: v })} />
      </div>
    </div>
    {/if}

    {#if section === 'Developer'}
    <div class="card sec">
      <h2>Developer mode</h2>
      <div class="hint" style="padding:0 0 4px;max-width:none">For people who run servers or want a closer look at how things work. Off by default. When it is on, a Developer tab appears in the sidebar, and each tool below has its own switch.</div>
      <div class="field">
        <div><div class="name">Developer mode<Reset label="developer mode" keys={['developer']} {cfg} {defaults} onreset={set} /></div><div class="hint">Shows the Developer tab.</div></div>
        <Toggle on={cfg.developer} label="Developer mode" onchange={(v) => { set({ developer: v }); prefs.developer = v }} />
      </div>
      {#if cfg.developer}
      <h2 style="margin-top:12px">Tools</h2>
      <div class="field">
        <div><div class="name">Server builder<Reset label="server builder" keys={['dev_server']} {cfg} {defaults} onreset={set} /></div><div class="hint">Turn a pack into server files: the mods that belong on a server, the settings, and a folder and zip for your host.</div></div>
        <Toggle on={cfg.dev_server} label="Server builder" onchange={(v) => { set({ dev_server: v }); prefs.dev_server = v }} />
      </div>
      {/if}
    </div>
    {/if}

    {#if section === 'Jar Audit'}
    <div class="card sec">
      <h2>Jar Audit</h2>
      <div class="field">
        <div><div class="name">Work offline<Reset label="work offline" keys={['audit_offline']} {cfg} {defaults} onreset={set} /></div><div class="hint">Jar Audit makes no network calls. It uses the saved answers and the local scan only. With this off, Berger sends file hashes (never the files themselves) to Modrinth to find out what each mod is.</div></div>
        <Toggle on={cfg.audit_offline} label="Run Jar Audit offline" onchange={(v) => set({ audit_offline: v })} />
      </div>
      <div class="field">
        <div><div class="name">Block launch when a mod is flagged<Reset label="block launch when a mod is flagged" keys={['block_flagged']} {cfg} {defaults} onreset={set} /></div><div class="hint">Off by default. A flagged mod only shows a notice above the pack. Turn this on if you want the game to refuse to start until you review or quarantine it. Flagged means the scan found patterns worth a look, not that a mod is malware.</div></div>
        <Toggle on={cfg.block_flagged} label="Block launch when a mod is flagged" onchange={(v) => set({ block_flagged: v })} />
      </div>
    </div>
    {/if}

    {#if section === 'Notifications'}
    <div class="card sec">
      <h2>Notifications</h2>
      <div class="field">
        <div><div class="name">Mod updates<Reset label="mod updates" keys={['notify_mods']} {cfg} {defaults} onreset={set} /></div><div class="hint">Tell me when mods in my packs have updates. Berger checks Modrinth when it starts, then every few hours. A pack can opt out in its own Settings tab.</div></div>
        <Toggle on={cfg.notify_mods} label="Tell me about mod updates" onchange={(v) => set({ notify_mods: v })} />
      </div>
      <div class="field">
        <div><div class="name">New Berger versions<Reset label="new berger versions" keys={['check_updates']} {cfg} {defaults} onreset={set} /></div><div class="hint">Tell me when a newer Berger Launcher is released on GitHub. Nothing about you is sent.</div></div>
        <Toggle on={cfg.check_updates} label="Tell me about new Berger versions" onchange={(v) => set({ check_updates: v })} />
      </div>
    </div>
    {/if}

    {#if section === 'Launcher'}
    <div class="card sec">
      <h2>Launcher</h2>
      <div class="field">
        <div><div class="name">Berger version <span class="betapill">Beta</span></div><div class="hint tnum">{sys.version}. {newer ? `Berger ${newer.version} is ready.` : 'Beta builds change often. Updates download inside Berger, with a progress bar.'}</div></div>
        <button class={newer ? 'btn primary' : 'btn'} onclick={() => (ui.appUpdate = true)}>{newer ? 'Update now' : 'Check for updates'}</button>
      </div>
      <DataFolder current={sys.data_dir} />
      {#if prefs.developer}
        <div class="field">
          <div><div class="name">Microsoft app ID override<Reset label="Microsoft app ID" keys={['client_id']} {cfg} {defaults} onreset={set} /></div><div class="hint">Berger signs in with its own app ID already. Only paste another one here if you built your own launcher registration. Leave it empty to use the built-in one.</div></div>
          <input class="in" style="width:280px" placeholder="Built in" value={cfg.client_id} oninput={(e) => set({ client_id: e.currentTarget.value.trim() })} aria-label="Microsoft app ID override" />
        </div>
      {/if}
      <div class="field">
        <div><div class="name">Show snapshots<Reset label="show snapshots" keys={['show_snapshots']} {cfg} {defaults} onreset={set} /></div><div class="hint">Adds snapshots and pre-releases to the version list when you make a pack.</div></div>
        <Toggle on={cfg.show_snapshots} label="Show snapshots" onchange={(v) => set({ show_snapshots: v })} />
      </div>
      <div class="field">
        <div><div class="name">Hide CurseForge<Reset label="hide curseforge" keys={['hide_curseforge']} {cfg} {defaults} onreset={set} /></div><div class="hint">CurseForge support is not in yet. When it is, this keeps Browse to Modrinth only.</div></div>
        <Toggle on={cfg.hide_curseforge} label="Hide CurseForge" onchange={(v) => set({ hide_curseforge: v })} />
      </div>
      <div class="field">
        <div><div class="name">Discord activity<Reset label="discord activity" keys={['discord_presence']} {cfg} {defaults} onreset={set} /></div><div class="hint">Shows "Playing Minecraft with Berger Launcher" on your Discord profile while you play. It only talks to the Discord app on this computer, so Discord needs to be open. {#if discordOk === false}Berger's Discord application is not set up in this version yet, so this switch does nothing for now.{/if}</div></div>
        <Toggle on={cfg.discord_presence} label="Discord activity" onchange={(v) => set({ discord_presence: v })} />
      </div>
      <div class="field">
        <div><div class="name">Show the pack name on Discord<Reset label="show the pack name" keys={['discord_show_pack']} {cfg} {defaults} onreset={set} /></div><div class="hint">Off: Discord only says you are playing Minecraft. On: it also names the pack, like "Playing Cozy Farm".</div></div>
        <Toggle on={cfg.discord_show_pack} label="Show the pack name on Discord" onchange={(v) => set({ discord_show_pack: v })} />
      </div>
      {#if prefs.developer}
      <div class="field">
        <div><div class="name">Discord application ID</div><div class="hint">For developers. Use your own Discord application instead of Berger's. Leave empty to use Berger's.</div></div>
        <input class="in" style="width:220px" value={cfg.discord_app_id} onchange={(e) => set({ discord_app_id: e.currentTarget.value.trim() })} aria-label="Discord application ID" placeholder="Application ID" />
      </div>
      {/if}
      <div class="field">
        <div><div class="name">Back up before changes<Reset label="back up before changes" keys={['backup_first']} {cfg} {defaults} onreset={set} /></div><div class="hint">Berger saves your mods and mod settings before it installs, updates, removes or adds files. Worlds are not part of these backups. Backups you make yourself always work.</div></div>
        <Toggle on={cfg.backup_first} label="Back up before changes" onchange={(v) => set({ backup_first: v })} />
      </div>
      <div class="field">
        <div><div class="name">Backups to keep<Reset label="backups to keep" keys={['max_backups']} {cfg} {defaults} onreset={set} /></div><div class="hint">Per pack. Berger saves one before it changes your mods, and deletes the oldest past this number.</div></div>
        <input class="in num" type="number" min="1" max="100" value={cfg.max_backups} onchange={(e) => set({ max_backups: Math.min(100, Math.max(1, Math.round(+e.currentTarget.value || 10))) })} aria-label="Backups to keep" />
      </div>
      <div class="field">
        <div><div class="name">Send crash reports<Reset label="send crash reports" keys={['crash_reports']} {cfg} {defaults} onreset={set} /></div><div class="hint">Off by default. Nothing is sent yet, even when this is on. It only records your choice for when reports exist.</div></div>
        <Toggle on={cfg.crash_reports} label="Send crash reports" onchange={(v) => set({ crash_reports: v })} />
      </div>
      <div class="field col">
        <div class="hint">Berger Launcher 0.1.0 · GPL-3.0 · No ads, no tracking. Not an official Minecraft product, and not approved by or associated with Mojang or Microsoft.</div>
      </div>
    </div>
    {/if}
    </div>
  </div>
  {/if}
</section>

<style>
  .betapill{display:inline-block;margin-left:6px;padding:0 6px;border:1px solid var(--line);border-radius:999px;color:var(--text-2);font-size:10px;line-height:16px;font-weight:500;vertical-align:1px}
  .two{display:grid;grid-template-columns:200px minmax(0,1fr);gap:32px;align-items:start}
  .snav{position:sticky;top:0;display:flex;flex-direction:column;gap:2px}
  .snav button{position:relative;height:32px;padding:0 12px;text-align:left;background:none;border:0;border-radius:var(--r-ctl);color:var(--text-2);transition:background-color var(--t-hover) var(--ease)}
  .snav button:hover{background:var(--bg-hover);color:var(--text-1)}
  .snav button.on{background:var(--bg-selected);color:var(--text-1)}
  .snav button.on::before{content:'';position:absolute;left:0;top:6px;bottom:6px;width:2px;background:var(--accent);border-radius:1px}
  .pane{display:flex;flex-direction:column;gap:16px;min-width:0;max-width:760px}
  .wallprev{position:relative;height:96px;width:100%;max-width:360px;border:1px solid var(--line-strong);border-radius:var(--r-panel);background:var(--wall-img,var(--bg-base)) center/cover no-repeat;overflow:hidden}
  :global(:root[data-wall='pixel']) .wallprev{image-rendering:pixelated}
  .wallprev.solid{background:var(--bg-base)}
  .wallprev .pc{position:absolute;left:12px;top:12px;width:42%;height:36px;border:1px solid var(--line);border-radius:var(--r-panel);background:var(--bg-raised)}
  .wallprev .pc.s{left:auto;right:12px;top:auto;bottom:12px;width:30%;height:28px}
  .dens{width:210px;flex-shrink:0}
  .dens input{width:100%;accent-color:var(--accent);margin:0}
  .ticks{display:flex;justify-content:space-between;padding:0 2px;margin-top:2px;font-size:12px;color:var(--text-3)}
  .ticks .on{color:var(--text-1);font-weight:600}
  .seg2{display:flex;flex-shrink:0;border:1px solid var(--line-strong);border-radius:var(--r-ctl);overflow:hidden}
  .seg2 button{height:28px;padding:0 12px;white-space:nowrap;background:none;border:0;color:var(--text-2)}
  .seg2 button+button{border-left:1px solid var(--line-strong)}
  .seg2 button.on{background:var(--btn-primary-bg);color:var(--btn-primary-fg)}
  .swatches{display:grid;grid-template-columns:repeat(auto-fill,minmax(112px,1fr));gap:8px}
  .sw{display:flex;align-items:center;gap:8px;height:32px;padding:0 8px;background:none;border:1px solid var(--line);border-radius:var(--r-ctl);font-size:12px;color:var(--text-2);text-align:left}
  .sw:hover{background:var(--bg-hover)}
  .sw.on{border-color:var(--text-1);color:var(--text-1)}
  .sw i{display:block;width:16px;height:16px;border-radius:2px;flex-shrink:0}
  .custom input{width:16px;height:16px;padding:0;border:0;background:none;flex-shrink:0}
  .rs{margin-left:8px;padding:0;background:none;border:0;color:var(--text-2);font-size:12px;text-decoration:underline}
  .rs:hover{color:var(--text-1)}
  .hex{font-size:12px;color:var(--text-2)}
  .well{position:relative;display:block;width:36px;height:24px;border:1px solid var(--line-strong);border-radius:var(--r-ctl);overflow:hidden;cursor:pointer}
  .well input{position:absolute;inset:-6px;width:60px;height:40px;opacity:0;cursor:pointer;padding:0;border:0}
  .field.col{flex-direction:column;align-items:stretch;gap:8px}
  .wide{width:100%}
  .tiers{display:grid;grid-template-columns:repeat(auto-fit,minmax(200px,1fr));gap:12px}
  .tier{padding:12px;display:flex;flex-direction:column;gap:8px}
  .tier.no{opacity:.5}
</style>

// Talks to the Rust core. Outside Tauri (plain browser) it returns sample data so the UI can be previewed.
const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

const defaults = {
  accent: 'graphite', theme: 'dark', ping_servers: true, memory_mb: 4096, jvm_preset: 'default', jvm_args: '', java_path: null, max_downloads: 8,
  width: 1280, height: 720, fullscreen: false, after_launch: 'keep', show_console: false,
  pre_launch: '', wrapper: '', post_exit: '', env: '', check_updates: true,
  client_id: '', show_snapshots: false, hide_curseforge: false, crash_reports: false, max_backups: 10, notify_mods: true,
  audit_offline: false, block_flagged: false, curseforge_proxy: ''
}
const sample = {
  mod: [{ name: 'sodium-fabric-0.6.1.jar', size: 1200000, enabled: true, is_dir: false }, { name: 'lithium-fabric-0.14.3.jar', size: 800000, enabled: true, is_dir: false }, { name: 'mapview-1.4.0.jar', size: 300000, enabled: false, is_dir: false }, { name: 'shadyutils-1.0.jar', size: 96000, enabled: true, is_dir: false }, { name: 'custom-private-1.0.jar', size: 410000, enabled: true, is_dir: false }, { name: 'oldlib-0.9.jar', size: 52000, enabled: true, is_dir: false }],
  resourcepack: [{ name: 'Faithful 32x.zip', size: 9000000, enabled: true, is_dir: false }],
  shaderpack: [{ name: 'ComplementaryShaders.zip', size: 2500000, enabled: true, is_dir: false }],
  world: [{ name: 'New World', size: 0, enabled: true, is_dir: true }]
}
const mock = {
  list_instances: () => [
    { id: 'survival', name: 'Survival+', loader: 'fabric', mc_version: '1.21.1', favorite: true, ready: true, overrides: {}, created: 3, tags: ['fabric', 'friends'], playtime_secs: 41520, last_played: 1765000000, shared_mods: null, cover: true, notes: '', mute_updates: false },
    { id: 'tech-pack', name: 'Tech Pack', loader: 'quilt', mc_version: '1.21.1', favorite: true, ready: false, overrides: {}, created: 2, tags: [], playtime_secs: 0, last_played: 0, shared_mods: null, cover: false, notes: '', mute_updates: false },
    { id: 'cozy-farm', name: 'Cozy Farm', loader: 'vanilla', mc_version: '1.20.1', favorite: false, ready: false, overrides: {}, created: 1, tags: [], playtime_secs: 3600, last_played: 1764000000, shared_mods: 'my-mods', cover: false, notes: '', mute_updates: false }
  ],
  mc_versions: () => ['1.21.4', '1.21.1', '1.20.1'],
  search_mods: ({ query, projectType, page = 0 }) => ({
    total: 137,
    hits: Array.from({ length: 20 }, (_, i) => ({ project_id: `p${page}-${i}`, slug: `sample-${i}`, title: ['Sodium', 'Lithium', 'Iris Shaders', 'Fabric API', 'Mod Menu'][i % 5] + (page || i >= 5 ? ` ${page * 20 + i + 1}` : ''), author: 'jellysquid3', description: `Sample ${projectType} for "${query}". A short line about what it does for the pack.`, downloads: Math.round(90000000 / (page * 20 + i + 1)), categories: [] }))
  }),
  resource_summary: () => ({ disk_bytes: 4_300_000_000, backup_bytes: 640_000_000, packs: 3, java: 'Automatic' }),
  pack_counts: () => ({ survival: 128, 'tech-pack': 214, 'cozy-farm': 0 }),
  installed_projects: () => ['b'],
  install_project: () => [{ title: 'Sodium' }, { title: 'Fabric API' }],
  upgrade_check: () => ({
    rows: [{ file: 'sodium.jar', status: 'ready', to: '0.6.1' }, { file: 'deepstorage.jar', status: 'beta', to: '5.1.0-beta.2' }, { file: 'mapview.jar', status: 'waiting', to: null }],
    summary: { ready: 1, beta: 1, waiting: 1 }
  }),
  create_instance: ({ name, loader, mcVersion }) => ({ id: name.toLowerCase(), name, loader, mc_version: mcVersion, favorite: false, ready: false, overrides: {}, created: Date.now() }),
  install_game: () => null, set_favorite: () => null, delete_instance: () => null,
  list_content: ({ kind }) => sample[kind] ?? [],
  toggle_content: ({ name }) => name + '.disabled', remove_content: () => null,
  add_files: ({ paths }) => paths.map((p) => ({ name: p, kind: 'mod', ok: true, message: '' })),
  open_folder: () => null,
  get_settings: () => ({ ...defaults, theme: (typeof localStorage !== 'undefined' && localStorage.getItem('berger-theme')) || 'dark' }), save_settings: () => null, save_overrides: () => null,
  system_info: () => ({ total_memory_mb: 16384, data_dir: 'C:\\Users\\you\\AppData\\Roaming\\berger-launcher', os: 'windows' }),
  recommended_memory: () => 6144,
  installed_records: () => [{ project_id: 'a', version_id: 'v1', title: 'Sodium', version_number: '0.6.1', file: 'sodium-fabric-0.6.1.jar', kind: 'mod' }, { project_id: 'l', version_id: 'v2', title: 'Lithium', version_number: '0.14.3', file: 'lithium-fabric-0.14.3.jar', kind: 'mod' }],
  list_accounts: () => [{ id: 'u1', name: 'Turner', active: true }],
  sign_in_start: () => ({ user_code: 'AB12CD34', device_code: 'dc', verification_uri: 'https://www.microsoft.com/link', interval: 5, expires_in: 900 }),
  sign_in_poll: () => false, set_active_account: () => null, remove_account: () => null,
  skin_profile: () => ({ id: 'u1', name: 'Turner', skins: [{ id: 's', state: 'ACTIVE', url: SKIN, variant: 'CLASSIC' }], capes: [{ id: 'c1', state: 'ACTIVE', url: '', alias: 'Migrator' }, { id: 'c2', state: 'INACTIVE', url: '', alias: 'Vanilla' }] }),
  upload_skin: () => null, set_cape: () => null,
  launch: () => null, kill_game: () => true, running_games: () => [],
  list_backups: () => [{ name: '1765000000-before-install.zip', reason: 'before install', created: 1765000000, size: 2400000 }, { name: '1764990000-manual.zip', reason: 'manual', created: 1764990000, size: 2300000 }],
  audit_mods: () => ({
    offline: false, note: null, unreadable: [], audited_at: 1765000000,
    entries: [
      { name: 'sodium-fabric-0.6.1.jar', enabled: true, size: 1200000, sha512: 'a1'.repeat(64), trust: 'verified', checked: true, cached: false, loader_note: null,
        registry: { source: 'modrinth', project_id: 'AANobbMI', project: 'Sodium', version: '0.6.1', matched_by: 'sha512' },
        scan: { loaders: ['fabric'], mod_id: 'sodium', nested_jars: 0, mixin_configs: 4, access_wideners: 1, signed: false, classes: 1840, short_names: 1210, non_ascii_names: 0, obfuscation: 'heavy', hits: [], flagged: false, incomplete: null } },
      { name: 'lithium-fabric-0.14.3.jar', enabled: true, size: 800000, sha512: 'b2'.repeat(64), trust: 'verified', checked: true, cached: true, loader_note: null,
        registry: { source: 'modrinth', project_id: 'gvQqBUqZ', project: 'Lithium', version: '0.14.3', matched_by: 'sha512' },
        scan: { loaders: ['fabric'], mod_id: 'lithium', nested_jars: 0, mixin_configs: 6, access_wideners: 0, signed: false, classes: 920, short_names: 12, non_ascii_names: 0, obfuscation: 'none', hits: [], flagged: false, incomplete: null } },
      { name: 'mapview-1.4.0.jar', enabled: false, size: 300000, sha512: 'c3'.repeat(64), trust: 'unknown', checked: true, cached: false, loader_note: 'Built for forge, and this pack uses fabric', registry: null,
        scan: { loaders: ['forge'], mod_id: 'mapview', nested_jars: 1, mixin_configs: 0, access_wideners: 0, signed: false, classes: 210, short_names: 0, non_ascii_names: 0, obfuscation: 'none', hits: [], flagged: false, incomplete: null } },
      { name: 'shadyutils-1.0.jar', enabled: true, size: 96000, sha512: 'd4'.repeat(64), trust: 'flagged', checked: true, cached: false, loader_note: null, registry: null,
        scan: { loaders: ['fabric'], mod_id: 'shadyutils', nested_jars: 0, mixin_configs: 1, access_wideners: 0, signed: false, classes: 31, short_names: 3, non_ascii_names: 0, obfuscation: 'none', flagged: true, incomplete: null,
          hits: [
            { rule: 'runs-programs', weight: 'medium', class: 'net/shady/utils/Updater.class', matched: ['java/lang/Runtime', 'getRuntime', 'exec'], why: 'Starts another program on the computer' },
            { rule: 'opens-network', weight: 'medium', class: 'net/shady/utils/Updater.class', matched: ['java/net/URL', 'openConnection'], why: 'Opens a network connection' },
            { rule: 'encodes-data', weight: 'medium', class: 'net/shady/utils/Updater.class', matched: ['java/util/Base64'], why: 'Uses Base64 or encryption' },
            { rule: 'exec-network-encoded', weight: 'high', class: 'net/shady/utils/Updater.class', matched: ['java/lang/Runtime', 'getRuntime', 'exec', 'java/net/URL', 'openConnection', 'java/util/Base64'], why: 'Runs programs, uses the network and encodes data in one class' }
          ] } },
      { name: 'custom-private-1.0.jar', enabled: true, size: 410000, sha512: 'e5'.repeat(64), trust: 'unknown', checked: true, cached: false, loader_note: null, registry: null,
        scan: { loaders: ['fabric'], mod_id: 'privatebits', nested_jars: 0, mixin_configs: 2, access_wideners: 0, signed: true, classes: 140, short_names: 0, non_ascii_names: 0, obfuscation: 'none', hits: [], flagged: false, incomplete: null } },
      { name: 'oldlib-0.9.jar', enabled: true, size: 52000, sha512: 'f6'.repeat(64), trust: 'known', checked: true, cached: true, loader_note: null,
        registry: { source: 'curseforge', project_id: '306612', project: null, version: 'oldlib-0.9.jar', matched_by: 'fingerprint' },
        scan: { loaders: ['fabric'], mod_id: 'oldlib', nested_jars: 0, mixin_configs: 0, access_wideners: 0, signed: false, classes: 18, short_names: 0, non_ascii_names: 0, obfuscation: 'none', hits: [], flagged: false, incomplete: null } }
    ],
    quarantined: [{ name: 'speedhack.jar', stored: 'speedhack.jar.disabled', sha512: '99'.repeat(64), at: 1764900000, reason: 'flagged by scan' }]
  }),
  quarantine_mod: ({ name }) => ({ name, stored: name + '.disabled', sha512: '00', at: 1765000000, reason: '' }),
  restore_mod: ({ stored }) => stored.replace(/\.disabled$/, ''),
  list_quarantined: () => [],
  create_backup: () => null, restore_backup: () => null, delete_backup: () => null,
  list_logs: () => [{ name: 'crash-reports/crash-2026-12-07_15.30.txt', kind: 'crash', size: 8200, modified: 1765000000 }, { name: 'logs/latest.log', kind: 'log', size: 52000, modified: 1765000100 }],
  read_log: () => ({ text: '---- Minecraft Crash Report ----\nDescription: Ticking entity\n\njava.lang.OutOfMemoryError: Java heap space\n\tat net.minecraft.Foo(Foo.java:12)', findings: [{ title: 'Ran out of memory', detail: "Give this pack more memory in its Settings tab." }] }),
  set_tags: () => null, shared_folders: () => ['my-mods'],
  check_updates: () => [{ project_id: 'a', title: 'Sodium', from: '0.6.1', to: '0.6.2', version_id: 'v9', version_type: 'release' }],
  install_version: () => ({ title: 'Sodium' }),
  project_versions: () => [{ id: 'v9', version_number: '0.6.2', version_type: 'release', date_published: '2026-12-01T00:00:00Z' }, { id: 'v1', version_number: '0.6.1', version_type: 'release', date_published: '2026-11-01T00:00:00Z' }],
  version_info: () => ({ changelog: 'Fixed a crash with shaders.\nImproved chunk loading.' }),
  pack_health: () => ({ score: 76, checked: 12, issues: [{ level: 'warn', text: 'Create needs Flywheel, which is not installed or is turned off.' }, { level: 'error', text: 'Iris is built for forge, not fabric.' }, { level: 'info', text: '2 mods were added by hand, so Berger cannot check them.' }] }),
  speed_pack: () => ({ installed: ['Sodium', 'Lithium'], skipped: ['modernfix'] }),
  check_mrpack: () => ({ name: 'Cool Pack', version: '1.2', mc_version: '1.21.1', loader: 'fabric', loader_version: '0.16.9', files: 84, overrides: 12, problems: [] }),
  import_mrpack: () => ({ id: 'cool-pack', name: 'Cool Pack', loader: 'fabric', mc_version: '1.21.1' }),
  export_mrpack: () => 'C:\\Users\\you\\AppData\\Roaming\\berger-launcher\\profiles\\survival\\exports\\survival.mrpack',
  hardware_scan: () => ({ cpu: 'AMD Ryzen 7 9850X3D', cores: 16, ram_mb: 32768, os: 'Windows 11' }),
  hardware_tiers: ({ ramMb }) => [{ name: 'Smooth', memory_mb: 4096, render_distance: 12, about: 'Vanilla or light mods plus performance mods. Up to about 30 mods.', fits: true }, { name: 'Balanced', memory_mb: 6144, render_distance: 16, about: 'A normal modded game with some shaders. Up to about 100 mods.', fits: ramMb >= 8192 }, { name: 'Heavy', memory_mb: 10240, render_distance: 12, about: 'Big modpacks with 200 or more mods. Shaders will cost frames.', fits: ramMb >= 16384 }],
  list_screenshots: () => Array.from({ length: 6 }, (_, i) => ({ pack: 'survival', name: `2026-12-0${i + 1}_21.${10 + i}.png`, modified: 1765000000 - i * 86400, size: 1800000 })),
  screenshot_data: () => 'data:image/svg+xml;utf8,' + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180"><rect width="320" height="180" fill="#1d2b3a"/><rect y="120" width="320" height="60" fill="#3b5d2e"/><circle cx="250" cy="40" r="18" fill="#fde047"/></svg>'),
  delete_screenshot: () => null,
  scan_launchers: () => [{ source: 'Prism / MultiMC', name: 'Create Adventures', path: 'C:\\Users\\you\\AppData\\Roaming\\PrismLauncher\\instances\\Create Adventures', mc_version: '1.20.1', loader: 'forge', mods: 64 }, { source: 'CurseForge app', name: 'All the Mods 9', path: 'C:\\Users\\you\\curseforge\\minecraft\\Instances\\All the Mods 9', mc_version: '1.20.1', loader: 'forge', mods: 412 }],
  check_launcher_folder: () => null,
  import_launcher: () => ({ id: 'create-adventures', name: 'Create Adventures', loader: 'forge', mc_version: '1.20.1' }),
  rename_instance: () => null, set_notes: () => null, set_cover_file: () => null, set_cover_screenshot: () => null, clear_cover: () => null,
  cover_data: ({ id }) => (id === 'survival' ? 'data:image/svg+xml;utf8,' + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="640" height="360"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#1d4e5f"/><stop offset="1" stop-color="#0f2a1d"/></linearGradient></defs><rect width="640" height="360" fill="url(#g)"/><rect y="250" width="640" height="110" fill="#3b5d2e"/><circle cx="520" cy="70" r="34" fill="#fde047"/></svg>') : null),
  duplicate_instance: ({ name }) => ({ id: 'copy', name, loader: 'fabric', mc_version: '1.21.1' }),
  mute_pack_updates: () => null,
  scan_updates: () => [{ id: 'survival', name: 'Survival+', updates: [{ project_id: 'a', title: 'Sodium', from: '0.6.1', to: '0.6.2', version_id: 'v9', version_type: 'release' }, { project_id: 'l', title: 'Lithium', from: '0.14.3', to: '0.14.4', version_id: 'v8', version_type: 'release' }] }],
  app_update: () => ({ version: '0.2.0', url: 'https://github.com/schelleyturner-blip/berger-launcher/releases/tag/v0.2.0' }),
  skin_file_data: () => SKIN,
  detect_java: () => [{ path: 'C:\\Program Files\\Eclipse Adoptium\\jdk-21\\bin\\java.exe', version: '21.0.5', managed: false }]
}

export async function call(cmd, args = {}) {
  if (inTauri) {
    const { invoke } = await import('@tauri-apps/api/core')
    return invoke(cmd, args)
  }
  return mock[cmd] ? mock[cmd](args) : null
}

// Events from Rust. In a plain browser, window.__emit(name, payload) fakes them for previews.
const fake = {}
if (typeof window !== 'undefined') window.__emit = (name, payload) => (fake[name] ?? []).forEach((f) => f(payload))

export async function listen(name, cb) {
  if (inTauri) {
    const { listen } = await import('@tauri-apps/api/event')
    return listen(name, (e) => cb(e.payload))
  }
  ;(fake[name] ??= []).push(cb)
  return () => (fake[name] = fake[name].filter((f) => f !== cb))
}

// Files dragged onto the window: { type: 'enter' | 'over' | 'drop' | 'leave', paths? }
export async function onDrop(cb) {
  if (inTauri) {
    const { getCurrentWebview } = await import('@tauri-apps/api/webview')
    return getCurrentWebview().onDragDropEvent((e) => cb(e.payload))
  }
  return listen('drag', cb)
}

// Twelve muted accents. Chroma and hue are fixed; lightness comes from the theme (see tokens.css).
export const accents = [
  ['graphite', 'Graphite', 0.012, 260], ['cobalt', 'Cobalt', 0.15, 258], ['slate', 'Slate Blue', 0.07, 262], ['forest', 'Forest', 0.1, 152],
  ['sage', 'Sage', 0.05, 140], ['ochre', 'Ochre', 0.11, 82], ['terracotta', 'Terracotta', 0.12, 42], ['clay', 'Clay', 0.07, 58],
  ['plum', 'Plum', 0.1, 330], ['crimson', 'Crimson', 0.16, 20], ['teal', 'Teal', 0.09, 192], ['sand', 'Sand', 0.04, 88]
]

// A preset name sets hue and chroma. A "#rrggbb" color is used as it is in both themes.
export function applyAccent(c) {
  const st = document.documentElement.style
  const p = accents.find((a) => a[0] === c)
  if (p) {
    st.removeProperty('--accent')
    st.setProperty('--accent-c', p[2])
    st.setProperty('--accent-h', p[3])
  } else if (/^#[0-9a-f]{3,8}$/i.test(c ?? '')) st.setProperty('--accent', c)
}

// "light", "dark" or "system". Saved in localStorage too, so the next start paints the right theme at once.
export const themeModes = [['light', 'Paper Light'], ['dark', 'Charcoal Dark'], ['system', 'System']]
const systemDark = () => typeof matchMedia !== 'undefined' && matchMedia('(prefers-color-scheme: dark)').matches
export const resolveTheme = (mode) => (mode === 'dark' || (mode === 'system' && systemDark()) ? 'dark' : 'light')
export function applyTheme(mode) {
  const root = document.documentElement
  try { localStorage.setItem('berger-theme', mode) } catch {}
  root.classList.add('no-anim')
  root.setAttribute('data-theme', resolveTheme(mode))
  void root.offsetHeight
  requestAnimationFrame(() => root.classList.remove('no-anim'))
}
export const fmtBytes = (n) => (n >= 1e9 ? (n / 1e9).toFixed(1) + ' GB' : n >= 1e6 ? Math.round(n / 1e6) + ' MB' : n >= 1e3 ? Math.round(n / 1e3) + ' KB' : n + ' B')

export const loaderLabel = { vanilla: 'Vanilla', fabric: 'Fabric', forge: 'Forge', neoforge: 'NeoForge', quilt: 'Quilt' }
export const fmtTime = (s) => (s >= 3600 ? Math.floor(s / 3600) + ' h ' + Math.floor((s % 3600) / 60) + ' min' : s >= 60 ? Math.floor(s / 60) + ' min' : s ? s + ' s' : 'Not played yet')
export const fmtDate = (s) => new Date(s * 1000).toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' })
const SKIN = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAABaUlEQVR4Xu3aIU/DQBQH8N4CH6JqlRhMg5ieqECRDIlugkHPAFkVksws6WdAk6UChUDVYJA4vgEWks6QkLz/bo+m7L3/L1kysd1t/3vXu/QaEqA4Tr+kj9S3l2IL2flNQH1IXvJc7H/Stqr2R5ofZwEDsDCKGgxAk54FDMDCKGoEtM73rTpMe+0C7RNYAe8PlbjT0ioXK7GJ5vVDtZPTcl8BWwcwnl0nF/dFF/jP9/uOUyBmBB/rpntZchDzZ07LzRSw5NcVOM+vxFWhbZfiVfto/qRaVd7upmL7aNWKvf8QNQUsYgAWRzVGQHMe+SzO0EcGha4p7iuAAQxan/+A+wCidoJDWJ88q7rNwLfdVwADUNWXAQzAwCCquA+AiIiIiIiIiPwRz+J3gc4a0fMFf33+j7i/I8QAUIlYp74GoDmPaJ8vQOf/iPsKYACoRKxzH8Dgzwf0ff6PuK8ABoBKxDoGYH2EEfcBfANQekVLlyEhlAAAAABJRU5ErkJggg=='
// How a trust level looks and reads. Color only ever appears as the dot.
export const trustMeta = {
  verified: { label: 'Verified', color: 'var(--ok)' },
  known: { label: 'Known file', color: 'var(--info)' },
  unknown: { label: 'Unrecognised', color: 'var(--text-3)' },
  flagged: { label: 'Review', color: 'var(--bad)' }
}
const srcName = { modrinth: 'Modrinth', curseforge: 'CurseForge' }
const how = { sha512: 'SHA-512', sha1: 'SHA-1', fingerprint: 'CurseForge fingerprint' }
// One plain sentence per jar, for the dot tooltip and the inspection drawer.
export function trustText(e, tip = false) {
  const r = e.registry
  const tail = e.cached ? ' Saved answer (Cached).' : !e.checked ? ' Not checked against a registry (offline or unreachable).' : ''
  if (e.trust === 'flagged') {
    const n = new Set((e.scan?.hits ?? []).filter((h) => h.weight !== 'low').map((h) => h.rule)).size
    return `The scan found ${n} ${n === 1 ? 'pattern' : 'patterns'} worth a look.${tip ? ' Click to see the exact strings.' : ''}` + (r?.project ? ` Registry: ${r.project}.` : '') + tail
  }
  if (e.trust === 'verified') return `${r.project}${r.version ? ' ' + r.version : ''} on ${srcName[r.source] ?? r.source}, matched by ${how[r.matched_by] ?? r.matched_by}.` + tail
  if (e.trust === 'known') return `Matches a published ${srcName[r.source] ?? r.source} file, but the project could not be named.` + tail
  return 'No match in the registries. Private builds and old files look like this, and most are fine.' + tail
}

export const kinds = [['mod', 'Mods'], ['resourcepack', 'Resource packs'], ['shaderpack', 'Shaders'], ['world', 'Worlds']]
export const fmtSize = (n) => (n >= 1e6 ? (n / 1e6).toFixed(1) + ' MB' : n >= 1e3 ? Math.round(n / 1e3) + ' KB' : n ? n + ' B' : '')

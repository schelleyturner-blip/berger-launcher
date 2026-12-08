// Talks to the Rust core. Outside Tauri (plain browser) it returns sample data so the UI can be previewed.
const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

const defaults = {
  accent: '#5eead4', memory_mb: 4096, jvm_preset: 'default', jvm_args: '', java_path: null, max_downloads: 8,
  width: 1280, height: 720, fullscreen: false, after_launch: 'keep', show_console: false,
  pre_launch: '', wrapper: '', post_exit: '', env: '', check_updates: true
}
const sample = {
  mod: [{ name: 'sodium-fabric-0.6.1.jar', size: 1200000, enabled: true, is_dir: false }, { name: 'lithium-fabric-0.14.3.jar', size: 800000, enabled: true, is_dir: false }, { name: 'mapview-1.4.0.jar', size: 300000, enabled: false, is_dir: false }],
  resourcepack: [{ name: 'Faithful 32x.zip', size: 9000000, enabled: true, is_dir: false }],
  shaderpack: [{ name: 'ComplementaryShaders.zip', size: 2500000, enabled: true, is_dir: false }],
  world: [{ name: 'New World', size: 0, enabled: true, is_dir: true }]
}
const mock = {
  list_instances: () => [
    { id: 'survival', name: 'Survival+', loader: 'fabric', mc_version: '1.21.1', favorite: true, ready: true, overrides: {}, created: 3 },
    { id: 'tech-pack', name: 'Tech Pack', loader: 'quilt', mc_version: '1.21.1', favorite: true, ready: false, overrides: {}, created: 2 },
    { id: 'cozy-farm', name: 'Cozy Farm', loader: 'vanilla', mc_version: '1.20.1', favorite: false, ready: false, overrides: {}, created: 1 }
  ],
  mc_versions: () => ['1.21.4', '1.21.1', '1.20.1'],
  search_mods: ({ query, projectType }) => [
    { project_id: 'a', slug: 'sodium', title: 'Sodium', author: 'jellysquid3', description: `Sample ${projectType} for "${query}".`, downloads: 90000000, categories: [] },
    { project_id: 'b', slug: 'lithium', title: 'Lithium', author: 'jellysquid3', description: 'Another sample result.', downloads: 60000000, categories: [] }
  ],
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
  get_settings: () => ({ ...defaults }), save_settings: () => null, save_overrides: () => null,
  system_info: () => ({ total_memory_mb: 16384, data_dir: 'C:\\Users\\you\\AppData\\Roaming\\berger-launcher', os: 'windows' }),
  recommended_memory: () => 6144,
  detect_java: () => [{ path: 'C:\\Program Files\\Eclipse Adoptium\\jdk-21\\bin\\java.exe', version: '21.0.5', managed: false }]
}

export async function call(cmd, args = {}) {
  if (inTauri) {
    const { invoke } = await import('@tauri-apps/api/core')
    return invoke(cmd, args)
  }
  return mock[cmd](args)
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

export function applyAccent(c) {
  document.documentElement.style.setProperty('--accent', c)
}

export const loaderLabel = { vanilla: 'Vanilla', fabric: 'Fabric', forge: 'Forge', neoforge: 'NeoForge', quilt: 'Quilt' }
export const kinds = [['mod', 'Mods'], ['resourcepack', 'Resource packs'], ['shaderpack', 'Shaders'], ['world', 'Worlds']]
export const fmtSize = (n) => (n >= 1e6 ? (n / 1e6).toFixed(1) + ' MB' : n >= 1e3 ? Math.round(n / 1e3) + ' KB' : n ? n + ' B' : '')

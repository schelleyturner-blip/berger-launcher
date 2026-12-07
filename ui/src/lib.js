// Talks to the Rust core. Outside Tauri (plain browser) it returns sample data so the UI can be previewed.
const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

const mock = {
  list_instances: () => [
    { id: 'survival', name: 'Survival+', loader: 'fabric', mc_version: '1.21.1', favorite: true, tags: [], created: 3 },
    { id: 'tech-pack', name: 'Tech Pack', loader: 'neoforge', mc_version: '1.21.1', favorite: true, tags: [], created: 2 },
    { id: 'cozy-farm', name: 'Cozy Farm', loader: 'fabric', mc_version: '1.20.1', favorite: false, tags: [], created: 1 }
  ],
  mc_versions: () => ['1.21.4', '1.21.1', '1.20.1'],
  search_mods: ({ query }) => [
    { project_id: 'a', slug: 'sodium', title: 'Sodium', author: 'jellysquid3', description: `Rendering engine rewrite (mock result for "${query}").`, downloads: 90000000, categories: ['optimization'] },
    { project_id: 'b', slug: 'lithium', title: 'Lithium', author: 'jellysquid3', description: 'Game logic optimizations with no gameplay changes.', downloads: 60000000, categories: ['optimization'] }
  ],
  upgrade_check: () => ({
    rows: [
      { file: 'sodium.jar', status: 'ready', to: '0.6.1' },
      { file: 'lithium.jar', status: 'ready', to: '0.14.3' },
      { file: 'deepstorage.jar', status: 'beta', to: '5.1.0-beta.2' },
      { file: 'mapview.jar', status: 'waiting', to: null }
    ],
    summary: { ready: 2, beta: 1, waiting: 1 }
  }),
  create_instance: ({ name, loader, mcVersion }) => ({ id: name.toLowerCase(), name, loader, mc_version: mcVersion, favorite: false, tags: [], created: Date.now() }),
  set_favorite: () => null,
  delete_instance: () => null
}

export async function call(cmd, args = {}) {
  if (inTauri) {
    const { invoke } = await import('@tauri-apps/api/core')
    return invoke(cmd, args)
  }
  return mock[cmd](args)
}

export const loaderLabel = { vanilla: 'Vanilla', fabric: 'Fabric', forge: 'Forge', neoforge: 'NeoForge', quilt: 'Quilt' }

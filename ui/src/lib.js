// Talks to the Rust core. Outside Tauri (plain browser) it returns sample data so the UI can be previewed.
const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

const defaults = {
  accent: 'cream', theme: 'dark', ping_servers: true, memory_mb: 4096, jvm_preset: 'default', jvm_args: '', java_path: null, max_downloads: 8,
  width: 1280, height: 720, fullscreen: false, after_launch: 'keep', show_console: false,
  pre_launch: '', wrapper: '', post_exit: '', env: '', check_updates: true,
  client_id: '', show_snapshots: false, hide_curseforge: false, crash_reports: false, max_backups: 10, backup_first: true, mascot_hats: true, ui_sounds: true, discord_presence: false, discord_show_pack: false, discord_app_id: '', notify_mods: true,
  audit_offline: false, block_flagged: false, curseforge_proxy: '',
  sync_options: false, sync_servers: false, sync_resourcepacks: false, keep_tweaks: false, developer: false, dev_server: false, colors_light: {}, colors_dark: {}, animations: true,
  bg_kind: 'stars', bg_style: 'dithered', bg_pixel: 'chunky', bg_contrast: 70, bg_veil: 55, bg_pixelate: false, bg_star_density: 3, bg_const_density: 3
}
const sample = {
  mod: [{ name: 'sodium-fabric-0.6.1.jar', size: 1200000, enabled: true, is_dir: false }, { name: 'lithium-fabric-0.14.3.jar', size: 800000, enabled: true, is_dir: false }, { name: 'mapview-1.4.0.jar', size: 300000, enabled: false, is_dir: false }, { name: 'shadyutils-1.0.jar', size: 96000, enabled: true, is_dir: false }, { name: 'custom-private-1.0.jar', size: 410000, enabled: true, is_dir: false }, { name: 'oldlib-0.9.jar', size: 52000, enabled: true, is_dir: false }],
  resourcepack: [{ name: 'Faithful 32x.zip', size: 9000000, enabled: true, is_dir: false }],
  shaderpack: [{ name: 'ComplementaryShaders.zip', size: 2500000, enabled: true, is_dir: false }],
  world: [{ name: 'New World', size: 0, enabled: true, is_dir: true }]
}

// A believable preview for the browser: 201 mods, a few of each kind of problem. Follows the options the page sends.
function mockPlan(target, options) {
  const names = ['Sodium', 'Lithium', 'Fabric API', 'Mod Menu', 'Iris Shaders', 'Create', 'Jade', 'Xaero Minimap', 'AppleSkin', 'Cloth Config', 'Farmers Delight', 'Sophisticated Backpacks']
  const build = (n, t = 'release') => ({ version_id: 'v' + n, version_number: '2.' + (n % 9) + '.0', version_type: t, file_name: 'mod.jar', url: '', sha512: '', size: 400000 })
  const mods = Array.from({ length: 201 }, (_, i) => {
    const title = names[i % names.length] + (i >= names.length ? ' ' + (Math.floor(i / names.length) + 1) : '')
    const file = title.toLowerCase().replace(/\s+/g, '-') + '.jar'
    return { file, enabled: true, title, project_id: 'p' + i, slug: file.slice(0, -4), verdict: 'ready', reason: `2.${i % 9}.0 is a release for ${target}.`, from: '1.' + (i % 9) + '.0', to: build(i), blocked_by: null, needed_by: [], nested_in: null, alternatives: [], notes: [] }
  })
  const set = (i, v) => Object.assign(mods[i], v)
  set(3, { title: 'Indium', file: 'indium.jar', verdict: 'replaced', to: null, reason: 'Sodium 0.6.0 and later has Fabric Rendering API support built in, and Indium does not work with it. Sodium is already in this pack, so Indium is dropped.' })
  set(14, { verdict: 'beta', to: build(14, 'beta'), reason: `Only a beta exists for ${target}: 3.0.0-beta.2. Berger does not pick one unless you allow it, because you use a release now.` })
  if (options.allow_beta?.includes(mods[14].file)) set(14, { verdict: 'ready', reason: `3.0.0-beta.2 is a beta for ${target}. You allowed it.` })
  set(27, { verdict: 'no_target', to: null, reason: `${mods[27].title} has no fabric build for ${target} on Modrinth yet.`, alternatives: [{ project_id: 'alt1', slug: 'other-minimap', title: 'Other Minimap', downloads: 4200000 }, { project_id: 'alt2', slug: 'mapper', title: 'Mapper', downloads: 910000 }] })
  if (options.pick?.[mods[27].file]) set(27, { verdict: 'replaced', title: mods[27].title + ' → Other Minimap', to: build(27), reason: 'You picked a replacement for it. Other Minimap 2.0.0 is a release for ' + target + '.' })
  set(41, { verdict: 'no_target', to: null, blocked_by: 'Cloth Config', reason: `${mods[41].title} 2.5.0 exists for ${target}, but it needs Cloth Config, which has no usable build for ${target}, so it cannot be ready.` })
  set(58, { verdict: 'no_target', to: null, file: 'homemade-1.0.jar', title: 'homemade-1.0', project_id: null, slug: null, from: null, reason: `Berger cannot find this file on Modrinth, so it cannot look for a ${target} build. It is probably a private or very old build. It would not be copied, because a jar made for 1.21.1 will not load on ${target}.` })
  for (let i = 60; i < 75; i++) set(i, { verdict: 'no_target', to: null, reason: `${mods[i].title} has no fabric build for ${target} on Modrinth yet.` })
  const nested = [{ file: '', enabled: true, title: 'jarjar-lib-1.0.jar', project_id: null, slug: null, verdict: 'unchanged', reason: 'Bundled inside create.jar, so it moves with that mod and is not downloaded on its own.', from: null, to: null, blocked_by: null, needed_by: [], nested_in: 'create.jar', alternatives: [], notes: [] }]
  const added = [{ file: '', enabled: true, title: 'Fabric Language Kotlin', project_id: 'fk', slug: 'fabric-language-kotlin', verdict: 'added', reason: 'Fabric Language Kotlin 1.13.0 is a release for ' + target + '. It is needed by jade.jar, create.jar.', from: null, to: build(900), blocked_by: null, needed_by: ['jade.jar', 'create.jar'], nested_in: null, alternatives: [], notes: [] }]
  if (options.add?.includes('iris')) added.push({ ...added[0], title: 'Iris Shaders', slug: 'iris', needed_by: [], reason: 'Added because you asked. 1.8.0 is a release for ' + target + '.' })
  const all = [...mods, ...nested, ...added]
  const irisIn = options.add?.includes('iris')
  const count = (v) => all.filter((m) => m.verdict === v && !m.nested_in).length
  const summary = { mods: 201, ready: count('ready'), replaced: count('replaced'), beta: count('beta'), no_target: count('no_target'), added: count('added'), bundled: 1, caution: 0, problem: 0, affected_servers: 1 }
  const rp = [
    { name: 'Faithful 32x.zip', size: 9000000, level: 'ready', reason: `Made for format 46, which includes the one ${target} uses (46).`, details: [], action: null },
    { name: 'Old Realistic.zip', size: 31000000, level: 'problem', reason: `Made for format 15, and ${target} uses 46. That is 31 formats behind. Many textures will probably not load.`, details: [], action: null },
    { name: 'Soft Edges.zip', size: 2100000, level: 'caution', reason: `Made for format 45, and ${target} uses 46. That is 1 format behind. Some textures may be missing or look wrong.`, details: [], action: null }
  ]
  const sh = [{ name: 'ComplementaryShaders.zip', size: 2500000, level: irisIn ? 'ready' : 'caution', reason: irisIn ? 'Copied. Iris will be in the new pack to run it.' : 'Copied, but the new pack would have no shader mod. Shaders need Iris.', details: [], action: irisIn ? null : { kind: 'add_mod', label: 'Add Iris', target: 'iris' } }]
  const worlds = [
    { name: 'Survival World', size: 412000000, level: 'caution', reason: 'Backed up and checked first, then copied. It has 2 datapacks. Datapacks are copied, but one written for an older version may stop working.', details: ['Last saved in Minecraft 1.21.1', 'Datapacks: vanilla_tweaks, coordinates'], action: null },
    { name: 'Creative Build', size: 88000000, level: 'ready', reason: `Backed up and checked first, then copied. Minecraft upgrades it the first time you open it in ${target}.`, details: ['Last saved in Minecraft 1.21.1'], action: null },
    { name: 'Old Adventure', size: 120000000, level: 'caution', reason: 'Backed up and checked first, then copied. It was saved before Minecraft 1.18, which changed world height. New terrain will not line up perfectly with old terrain at the edges.', details: ['Last saved in Minecraft 1.16.5'], action: null }
  ]
  const servers = [
    { name: 'Friends SMP', address: 'play.friends.example', level: 'caution', reports: 'Paper 1.21.1', reason: `Reports 1.21.1, and the new pack runs ${target}. If the server uses ViaVersion it may still let you in, otherwise it will not.` },
    { name: 'Creative Hub', address: 'creative.example:25570', level: 'ready', reports: target, reason: `Reports ${target}, which matches ${target}.` },
    { name: 'Old Server', address: '10.0.0.4', level: 'unchecked', reports: null, reason: 'Not checked: it did not answer within 2 seconds.' }
  ]
  const settings = [
    { name: 'options.txt', size: 4100, level: 'ready', reason: 'Copied. The version: line changes from 3955 to 4189 so ' + target + ' knows which version wrote it.', details: [], action: null },
    { name: 'config (86 files)', size: 1800000, level: 'ready', reason: 'Copied exactly as they are. Berger never merges or edits them and keeps any keys it does not know. A mod that changed its config format may ignore or reset its file.', details: [], action: null },
    { name: 'Not copied', size: 210000000, level: 'ready', reason: 'These stay with the original pack, which is never changed.', details: ['logs: Old logs.', 'crash-reports: Old crash reports.', 'screenshots: Screenshots stay with the original pack. Nothing is lost.', 'session.lock: never copied, it only means a world is open.'], action: null }
  ]
  const lv = (l) => [...rp, ...sh, ...worlds, ...settings].filter((r) => r.level === l).length
  summary.caution = lv('caution')
  summary.problem = lv('problem')
  return {
    schema: 1, generated_at: 1765000000, source: { id: 'survival', name: 'Survival+', loader: 'fabric', mc_version: '1.21.1' },
    target: { mc_version: target, loader: 'fabric', new_name: `Survival+ (${target})`, data_version: 4189, resource_format: 46, loader_build: '0.16.9', loader_ok: true },
    options, mods: all, resource_packs: rp, shaders: sh, worlds, servers, settings, summary,
    readiness: Math.round(((summary.ready + summary.replaced) / summary.mods) * 100), notes: []
  }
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
  jump_back: () => ({ pack_id: 'survival', pack_name: 'Survival+', kind: window.__jump ?? 'server', name: 'play.example.net', label: 'Block Party SMP' }),
  server_status: ({ address }) => (window.__down ? { online: false, players: 0, max: 0, ms: 0, version: '', motd: '', why: 'could not connect' } : { online: true, players: address.startsWith('play') ? 12 : 3, max: 50, ms: 38, version: 'Paper 1.21.4', motd: 'Welcome to the party', why: '' }),
  storage_report: () => {
    const n = (name, kind, bytes, children = [], extra = {}) => ({ name, kind, bytes, id: null, shared: false, children, ...extra })
    const worlds = [n('Hardcore Island', 'world', 1_900_000_000), n('Creative Build', 'world', 640_000_000), n('Test', 'world', 38_000_000)]
    const mods = [n('Distant Horizons-2.3.jar', 'mods', 52_000_000), n('Create-0.6.jar', 'mods', 31_000_000), n('Sodium-0.6.jar', 'mods', 1_400_000), n('94 smaller ones', 'mods', 410_000_000)]
    const surv = n('Survival+', 'pack', 3_700_000_000, [n('Worlds', 'worlds', 2_578_000_000, worlds), n('Backups', 'backups', 640_000_000, [n('before-update-1.zip', 'backup', 420_000_000), n('manual.zip', 'backup', 220_000_000)]), n('Mods', 'mods', 494_400_000, mods), n('Screenshots', 'screenshots', 120_000_000), n('Everything else', 'other', 20_000_000)], { id: 'survival' })
    const tech = n('Tech Pack', 'pack', 1_100_000_000, [n('Mods', 'mods', 720_000_000), n('Worlds', 'worlds', 300_000_000, [n('Factory', 'world', 300_000_000)]), n('Mods', 'mods', 0, [], { shared: true })], { id: 'tech-pack' })
    const farm = n('Cozy Farm', 'pack', 210_000_000, [n('Worlds', 'worlds', 180_000_000, [n('Farm', 'world', 180_000_000)]), n('Everything else', 'other', 30_000_000)], { id: 'cozy-farm' })
    const sh = n('Game files all packs share', 'shared', 1_450_000_000, [n('Game assets (sounds and textures)', 'shared', 900_000_000), n('Libraries', 'shared', 400_000_000), n('Game versions', 'shared', 150_000_000)])
    const java = n('Java', 'java', 620_000_000, [n('java-runtime-delta', 'java', 310_000_000), n('java-runtime-gamma', 'java', 310_000_000)])
    const groups = [surv, sh, tech, java, farm]
    return { total: groups.reduce((a, g) => a + g.bytes, 0), root: 'C:\\Users\\you\\AppData\\Roaming\\berger-launcher\\data', free: 412_000_000_000, disk: 1_000_000_000_000, groups }
  },
  resource_summary: () => ({ disk_bytes: 4_300_000_000, backup_bytes: 640_000_000, packs: 3, java: 'Automatic' }),
  pack_counts: () => ({ survival: 128, 'tech-pack': 214, 'cozy-farm': 0 }),
  installed_projects: () => ['b'],
  plan_install: ({ project }) => (project === 'solo' ? [{ project_id: 'solo', title: 'Solo Mod', version_number: '1.0', file: 'solo.jar', size: 90000, dependency: false }] : [{ project_id: 'AANobbMI', title: 'Sodium', version_number: '0.6.2', file: 'sodium-fabric-0.6.2.jar', size: 1200000, dependency: false }, { project_id: 'P7dR8mSH', title: 'Fabric API', version_number: '0.105.0', file: 'fabric-api-0.105.0.jar', size: 2300000, dependency: true }, { project_id: 'cloth', title: 'Cloth Config API', version_number: '15.0.1', file: 'cloth-config-15.0.1.jar', size: 640000, dependency: true }]),
  install_project: () => [{ title: 'Sodium' }, { title: 'Fabric API' }],
  upgrade_incomplete: () => (typeof window !== 'undefined' && window.__mockLeft ? window.__mockLeft : []),
  upgrade_cancel: () => { if (typeof window !== 'undefined') window.__cancelled = true; return true },
  upgrade_rollback: () => null,
  upgrade_report: () => null,
  upgrade_test_launch: () => ({ passed: true, outcome: 'The game was still running after 120 seconds.', code: null, secs: 120, log_tail: [] }),
  upgrade_run: ({ id, target }) => mockRun(id, target),
  upgrade_preview: ({ target, options }) => mockPlan(target, options ?? {}),
  export_upgrade_plan: ({ plan }) => 'C:\\Users\\you\\AppData\\Roaming\\berger-launcher\\exports\\upgrade-plan ' + plan.target.new_name,
  create_instance: ({ name, loader, mcVersion }) => ({ id: name.toLowerCase(), name, loader, mc_version: mcVersion, favorite: false, ready: false, overrides: {}, created: Date.now() }),
  install_game: () => null, set_favorite: () => null, delete_instance: () => null,
  list_content: ({ kind }) => sample[kind] ?? [],
  toggle_content: ({ name }) => name + '.disabled', remove_content: () => null,
  add_files: ({ paths }) => paths.map((p) => ({ name: p, kind: 'mod', ok: true, message: '' })),
  open_folder: () => null,
  copy_pack_settings: ({ from, to }) => { if (from === to) throw 'Pick a different pack to copy from.'; return null },
  app_update_check: () => {
    const w = typeof window !== 'undefined' ? window : {}
    if (w.__upd === 'notset') return { setup: false, current: '0.1.0', update: null }
    if (w.__upd === 'none') return { setup: true, current: '0.1.0', update: null }
    if (w.__upd === 'checkfail') throw 'Could not reach GitHub. Check your internet connection.'
    return { setup: true, current: '0.1.0', update: { version: '0.2.0', notes: 'Berger Launcher v0.2.0\n\nNew: Files tab, worlds and servers Quick Play, reset buttons, log folding.\nFixed: a crash when opening an empty Worlds tab.' } }
  },
  app_update_install: async () => {
    const w = typeof window !== 'undefined' ? window : {}
    const total = 41000000
    for (let i = 1; i <= 8; i++) {
      w.__emit?.('app-update', { stage: 'download', done: Math.round((total * i) / 8), total })
      await new Promise((r) => setTimeout(r, w.__fast ? 0 : 350))
    }
    if (w.__upd === 'fail') throw 'The download was cut off. Nothing was changed.'
    w.__emit?.('app-update', { stage: 'install', done: total, total })
    return null
  },
  default_settings: () => defaults,
  get_settings: () => ({ ...defaults, theme: (typeof localStorage !== 'undefined' && localStorage.getItem('berger-theme')) || 'dark' }), save_settings: () => null, save_overrides: () => null,
  system_info: () => ({ version: '0.1.0', total_memory_mb: 16384, data_dir: 'C:\\Users\\you\\AppData\\Roaming\\berger-launcher', os: 'windows' }),
  recommended_memory: () => 6144,
  installed_icons: () => [{ project_id: 'a', version_id: 'v1', title: 'Sodium', version_number: '0.6.1', file: 'sodium-fabric-0.6.1.jar', kind: 'mod', icon: SKIN }, { project_id: 'l', version_id: 'v2', title: 'Lithium', version_number: '0.14.3', file: 'lithium-fabric-0.14.3.jar', kind: 'mod' }],
  list_accounts: () => [{ id: 'u1', name: 'Turner', active: true, needs_signin: false }], check_accounts: () => null,
  sign_in_start: () => ({ user_code: 'AB12CD34', device_code: 'dc', verification_uri: 'https://www.microsoft.com/link', interval: 5, expires_in: 900 }),
  sign_in_poll: () => false, set_active_account: () => null, remove_account: () => null,
  skin_profile: () => ({ id: 'u1', name: 'Turner', skins: [{ id: 's', state: 'ACTIVE', url: SKIN, variant: 'CLASSIC' }], capes: [{ id: 'c1', state: 'ACTIVE', url: 'http://textures.minecraft.net/texture/c1', alias: 'Migrator' }, { id: 'c2', state: 'INACTIVE', url: 'http://textures.minecraft.net/texture/c2', alias: 'Vanilla' }] }),
  server_catalog: () => ({
    hosts: [{ id: 'pebble', name: 'Pebble Host', runs_jar: false, note: 'This host runs the server program for you. In its panel, pick the same Minecraft version and loader as the pack, then upload what is in the zip.' }, { id: 'panel', name: 'Another hosting panel', runs_jar: false, note: 'This host runs the server program for you. In its panel, pick the same Minecraft version and loader as the pack, then upload what is in the zip.' }, { id: 'self', name: 'My own computer or VPS', runs_jar: true, note: 'Berger adds the server program and start scripts, so it runs with one double click.' }],
    software: [{ id: 'auto', name: 'Same as the pack', note: '', can_fetch: true }, { id: 'paper', name: 'Paper (plugins)', note: '', can_fetch: true }, { id: 'vanilla', name: 'Vanilla', note: '', can_fetch: true }],
    props: [{ key: 'motd', label: 'Message of the day', hint: 'The line players see under the server name.', kind: 'text', default: 'A Minecraft Server', choices: [] }, { key: 'max-players', label: 'Player limit', hint: 'How many people can be on at once.', kind: 'number', default: '20', choices: [] }, { key: 'difficulty', label: 'Difficulty', hint: 'How hard the game is for everyone.', kind: 'choice', default: 'easy', choices: ['peaceful', 'easy', 'normal', 'hard'] }, { key: 'pvp', label: 'Players can hurt each other', hint: 'Turn off for a friendly server.', kind: 'bool', default: 'true', choices: [] }]
  }),
  server_config: () => ({ host: 'pebble', software: 'auto', memory_mb: 4096, accept_eula: false, properties: {}, overrides: {} }),
  server_save: () => null,
  server_plan: () => ({ mc_version: '1.21.1', loader: 'fabric', loader_version: '0.16.9', java: 21, notes: [], items: [{ file: 'sodium.jar', title: 'Sodium', icon: SKIN, side: 'client', include: false, default_include: false, why: 'Client only. A server cannot load it.' }, { file: 'lithium.jar', title: 'Lithium', icon: null, side: 'both', include: true, default_include: true, why: 'Works on servers.' }, { file: 'fabric-api.jar', title: 'Fabric API', icon: null, side: 'both', include: true, default_include: true, why: 'Works on servers.' }, { file: 'custom.jar', title: 'custom.jar', icon: null, side: 'unknown', include: false, default_include: false, why: 'Not on Modrinth, so Berger cannot tell. Turn it on if it belongs on the server.' }] }),
  server_build: () => ({ dir: 'C:\\Users\\you\\AppData\\Roaming\\Berger\\servers\\survival', zip: 'C:\\Users\\you\\AppData\\Roaming\\Berger\\servers\\survival.zip', mods: 2, jar: null, notes: [] }),
  server_open: () => null,
  share_export: () => 'BERGER1:xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx',
  share_preview: () => ({ name: 'Survival Plus', loader: 'fabric', mc_version: '1.21.1', mods: ['Sodium', 'Lithium', 'Fabric API', 'Iris Shaders'].map((t, i) => ({ project: 'p' + i, version: 'v' + i, title: t, number: '1.0' })), others: ['custom-tweak.jar'], missing: 0, update: null }),
  share_install: () => ({ id: 'survival-plus', name: 'Survival Plus' }), share_apply: () => ({ added: 1, updated: 2, removed: 0, skipped: 0, failed: [] }),
  set_accept_updates: () => null, set_game_sync: () => null,
  texture_data: () => SKIN, upload_skin: () => null, set_cape: () => null,
  launch: (a) => { if (typeof window !== 'undefined') (window.__launched ??= []).push(a); return null }, kill_game: () => true, running_games: () => [],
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
  read_log: ({ full }) => ({ lines: 40213, hidden: full ? 0 : 40201, text: full ? 'Failed to load texture\n'.repeat(60) : '[10:00:00] [Render thread/WARN]: Failed to load texture\n    ... the line above came round 40199 more times (40199 lines hidden)\n---- Minecraft Crash Report ----\nDescription: Ticking entity\n\njava.lang.OutOfMemoryError: Java heap space\n\tat net.minecraft.Foo(Foo.java:12)', findings: [{ title: 'Ran out of memory', detail: "Give this pack more memory in its Settings tab." }] }),
  set_tags: () => null, shared_folders: () => ['my-mods'],
  check_updates: () => [{ project_id: 'a', title: 'Sodium', from: '0.6.1', to: '0.6.2', version_id: 'v9', version_type: 'release' }],
  install_version: () => ({ title: 'Sodium' }),
  project_versions: () => [{ id: 'v9', version_number: '0.6.2', version_type: 'release', date_published: '2026-12-01T00:00:00Z' }, { id: 'v1', version_number: '0.6.1', version_type: 'release', date_published: '2026-11-01T00:00:00Z' }],
  version_info: () => ({ changelog: 'Fixed a crash with shaders.\nImproved chunk loading.' }),
  pack_health: () => ({ score: 76, checked: 12, issues: [{ level: 'warn', text: 'Create needs Flywheel, which is not installed or is turned off.' }, { level: 'error', text: 'Iris is built for forge, not fabric.' }, { level: 'info', text: '2 mods were added by hand, so Berger cannot check them.' }] }),
  speed_plan: () => ({ ram: { current_mb: 2048, suggested_mb: 6144, total_mb: 16384, mod_count: 84, verdict: 'raise' }, flags: { current: 'default', suggested: 'optimized', change: true }, mods: [{ slug: 'sodium', title: 'Sodium', why: 'Draws the world much faster. The biggest FPS gain.', state: 'have' }, { slug: 'lithium', title: 'Lithium', why: 'Makes game logic faster, so less lag in big worlds.', state: 'add' }, { slug: 'ferrite-core', title: 'FerriteCore', why: 'Uses less memory.', state: 'add' }, { slug: 'modernfix', title: 'ModernFix', why: 'Faster loading and less memory.', state: 'add' }, { slug: 'immediatelyfast', title: 'ImmediatelyFast', why: 'Faster menus, text and the hotbar.', state: 'none' }, { slug: 'entityculling', title: 'Entity Culling', why: 'Skips drawing mobs you cannot see.', state: 'add' }] }),
  crash_info: () => ({ source: 'crash-reports/crash-2026-12-13_16.40.txt', findings: [{ title: 'The crash points at', detail: 'Sodium (sodium), Create (create)\nTry turning it off in the Mods tab, or update it. "Find the crashing mod" in Health can confirm it.' }, { title: 'A mod is missing something it needs', detail: 'Mod ID: flywheel' }], suspects: ['Sodium (sodium)', 'Create (create)'], key_lines: ['Description: Rendering screen', 'Caused by: java.lang.NullPointerException: Cannot invoke "Object.hashCode()"'], report: 'Berger crash report\nFrom: crash-reports/crash-2026-12-13_16.40.txt\n' }),
  pack_needs: () => (typeof window !== 'undefined' && window.__needs === 'none' ? [] : [{ project_id: 'flywheel', title: 'Flywheel', icon: null, needed_by: ['Create'], state: 'missing', file: null, available: true }, { project_id: 'lib', title: 'Cloth Config API', icon: null, needed_by: ['Iris Shaders', 'Xaero Minimap'], state: 'off', file: 'cloth-config.jar', available: true }, { project_id: 'old', title: 'Oldie Library', icon: null, needed_by: ['Legacy Tools'], state: 'missing', file: null, available: false }]),
  play_sessions: () => mockSessions(),
  discord_available: () => false,
  modpack_update: ({ id }) => (typeof window !== 'undefined' && window.__mp === 'none') || id !== 'survival' ? null : { title: 'Cozy Farm Pack', project_id: 'cozy', current: '1.2.0', latest: '1.3.0', version_id: 'v13', changelog: '## 1.3.0\n- Added Farmers Delight\n- Fixed the crash when opening the map\n- Updated Sodium' },
  update_modpack: () => ({ id: 'cozy-farm-130', name: 'Cozy Farm Pack 1.3.0', loader: 'fabric', mc_version: '1.21.1', favorite: false, ready: false, overrides: {}, created: 2, tags: [], playtime_secs: 0 }),
  speed_pack: () => ({ installed: ['Sodium', 'Lithium'], skipped: ['modernfix'] }),
  check_mrpack: () => ({ name: 'Cool Pack', version: '1.2', mc_version: '1.21.1', loader: 'fabric', loader_version: '0.16.9', files: 84, overrides: 12, problems: [] }),
  pick_wallpaper_file: () => null,
  set_wallpaper: () => 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAADCAYAAAC09K7GAAAAFklEQVR4nGNgYGD4z8DAwMDAyMDAAAAEAAH/tbnHhAAAAABJRU5ErkJggg==',
  wallpaper_data: () => null,
  clear_wallpaper: () => null,
  install_modrinth_pack: () => ({ id: 'cool-pack', name: 'Cool Pack', loader: 'fabric', mc_version: '1.21.1' }),
  import_mrpack: () => ({ id: 'cool-pack', name: 'Cool Pack', loader: 'fabric', mc_version: '1.21.1' }),
  export_mrpack: () => 'C:\\Users\\you\\AppData\\Roaming\\berger-launcher\\profiles\\survival\\exports\\survival.mrpack',
  hardware_scan: () => ({ cpu: 'AMD Ryzen 7 9850X3D', cores: 16, ram_mb: 32768, os: 'Windows 11' }),
  hardware_tiers: ({ ramMb }) => [{ name: 'Smooth', memory_mb: 4096, render_distance: 12, about: 'Vanilla or light mods plus performance mods. Up to about 30 mods.', fits: true }, { name: 'Balanced', memory_mb: 6144, render_distance: 16, about: 'A normal modded game with some shaders. Up to about 100 mods.', fits: ramMb >= 8192 }, { name: 'Heavy', memory_mb: 10240, render_distance: 12, about: 'Big modpacks with 200 or more mods. Shaders will cost frames.', fits: ramMb >= 16384 }],
  list_screenshots: () => [0, 1, 2, 5, 9, 16, 24, 40, 70, 120, 200, 330, 420, 500].map((d, i) => ({ pack: i % 3 ? 'survival' : 'create', name: `shot_${i}.png`, modified: 1765000000 - d * 86400, size: 1800000 })),
  screenshot_data: () => 'data:image/svg+xml;utf8,' + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180"><rect width="320" height="180" fill="#1d2b3a"/><rect y="120" width="320" height="60" fill="#3b5d2e"/><circle cx="250" cy="40" r="18" fill="#fde047"/></svg>'),
  delete_screenshot: () => null,
  scan_launchers: () => [{ source: 'Prism / MultiMC', name: 'Create Adventures', path: 'C:\\Users\\you\\AppData\\Roaming\\PrismLauncher\\instances\\Create Adventures', mc_version: '1.20.1', loader: 'forge', mods: 64 }, { source: 'CurseForge app', name: 'All the Mods 9', path: 'C:\\Users\\you\\curseforge\\minecraft\\Instances\\All the Mods 9', mc_version: '1.20.1', loader: 'forge', mods: 412 }],
  check_launcher_folder: () => null,
  scan_launcher_folder: () => [{ source: 'Modrinth App', name: 'My Main Pack', path: 'C:\\Users\\you\\AppData\\Roaming\\ModrinthApp\\profiles\\Main Pack', mc_version: '1.21.1', loader: 'fabric', mods: 112 }],
  pick_folder: () => 'C:\\Users\\you\\AppData\\Roaming\\ModrinthApp',
  import_launcher: () => ({ id: 'create-adventures', name: 'Create Adventures', loader: 'forge', mc_version: '1.20.1' }),
  rename_instance: () => null, set_notes: () => null, set_cover_file: () => null, set_cover_screenshot: () => null, set_cover_data: () => null, clear_cover: () => null,
  cover_data: ({ id }) => (id === 'survival' ? 'data:image/svg+xml;utf8,' + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="640" height="360"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#1d4e5f"/><stop offset="1" stop-color="#0f2a1d"/></linearGradient></defs><rect width="640" height="360" fill="url(#g)"/><rect y="250" width="640" height="110" fill="#3b5d2e"/><circle cx="520" cy="70" r="34" fill="#fde047"/></svg>') : null),
  duplicate_instance: ({ name }) => ({ id: 'copy', name, loader: 'fabric', mc_version: '1.21.1' }),
  mute_pack_updates: () => null,
  scan_updates: () => [{ id: 'survival', name: 'Survival+', updates: [{ project_id: 'a', title: 'Sodium', from: '0.6.1', to: '0.6.2', version_id: 'v9', version_type: 'release' }, { project_id: 'l', title: 'Lithium', from: '0.14.3', to: '0.14.4', version_id: 'v8', version_type: 'release' }] }],
  app_update: () => ({ version: '0.2.0', url: 'https://github.com/schelleyturner-blip/berger-launcher/releases/tag/v0.2.0' }),
  skin_file_data: () => SKIN,
  saved_skins: () => [{ id: 'a1', name: 'Red hoodie', variant: 'classic' }, { id: 'a2', name: 'Night shift', variant: 'slim' }],
  save_skin: () => ({ id: 'a3', name: 'New skin', variant: 'classic' }),
  rename_saved_skin: () => null, delete_saved_skin: () => null, wear_saved_skin: () => null,
  saved_skin_data: () => SKIN,
  pick_skin_file: () => 'C:\\Users\\you\\Downloads\\skin.png',
  tick_latest: () => (typeof window !== 'undefined' && window.__fc === 'empty' ? null : fcTick()),
  tick_import_file: ({ thread }) => fcTick(thread),
  tick_import_link: ({ thread }) => fcTick(thread),
  bench_latest: () => (typeof window !== 'undefined' && (window.__fc === 'empty' || window.__fc === 'nobench') ? null : fcBench()),
  bench_probe_status: () => (typeof window !== 'undefined' && window.__fc === 'empty' ? { installed: false, path: 'C:\\Users\\you\\AppData\\Roaming\\berger-launcher\\probe\\berger-probe-fabric.jar', blocked: null } : { installed: true, path: '', blocked: null }),
  bench_worlds: () => ['Creative Build', 'Survival Main'],
  bench_run: ({ id }) => mockBench(id),
  bench_cancel: () => { if (typeof window !== 'undefined') window.__cancelled = true; return true },
  data_old_folder: () => (typeof window !== 'undefined' && window.__old ? ['C:\\Users\\you\\AppData\\Roaming\\berger-launcher\\data', 31400000000] : null),
  data_move_preview: ({ dest }) => {
    const base = { from: 'C:\\Users\\you\\AppData\\Roaming\\berger-launcher\\data', to: dest, files: 48210, bytes: 31400000000, free: 412000000000, ok: true, problems: [], suggested: null }
    if (/^[A-Za-z]:\\?$/.test(dest)) return { ...base, ok: false, problems: ['That is the top of a drive. Berger needs its own folder inside it.'], suggested: dest.replace(/\\?$/, '\\') + 'Berger Launcher' }
    if (!/^[A-Za-z]:\\/.test(dest)) return { ...base, ok: false, problems: ['Type or choose the whole folder path, such as D:\\Games\\Berger Launcher.'] }
    if (/full/i.test(dest)) return { ...base, ok: false, free: 9000000000, problems: ['Not enough room there. The move needs about 33.1 GB and the drive has 9.0 GB free.'] }
    return base
  },
  data_move_run: async ({ dest }) => {
    const w = typeof window !== 'undefined' ? window : {}
    const total = 31400000000
    for (let i = 1; i <= 5; i++) {
      if (w.__cancelled) { w.__cancelled = false; throw 'Cancelled.' }
      w.__emit?.('data-move', { stage: 'copy', done: Math.round((total * i) / 6), total, message: 'profiles/survival/mods/sodium-fabric-0.6.2.jar' })
      await new Promise((r) => setTimeout(r, w.__fast ? 0 : 400))
    }
    w.__emit?.('data-move', { stage: 'check', done: total, total, message: 'Every file was checked' })
    return { from: 'C:\\Users\\you\\AppData\\Roaming\\berger-launcher\\data', to: dest, files: 48210, bytes: total, restart_required: true }
  },
  data_move_cancel: () => { if (typeof window !== 'undefined') window.__cancelled = true; return true },
  data_delete_old: () => 31400000000,
  restart_app: () => null,
  storage_status: () => (typeof window !== 'undefined' && window.__mockStorage) || { needed: false, missing: null, default_dir: 'C:\\Users\\you\\AppData\\Roaming\\berger-launcher' },
  storage_drives: () => [
    { name: 'Windows', mount: 'C:\\', free: 38e9, total: 237e9, removable: false, suggested: 'C:\\Berger Launcher' },
    { name: 'Games', mount: 'D:\\', free: 612e9, total: 931e9, removable: false, suggested: 'D:\\Berger Launcher' },
    { name: 'USB Drive', mount: 'E:\\', free: 58e9, total: 119e9, removable: true, suggested: 'E:\\Berger Launcher' }
  ],
  storage_choose: () => null,
  storage_forget: () => null,
  list_places: () => ({
    worlds: [{ name: 'New World', modified: 1765000000 }],
    servers: typeof window !== 'undefined' && window.__noServers ? [] : [{ name: 'Friends SMP', address: 'play.friends.example:25570' }, { name: 'Hypixel', address: 'mc.hypixel.net' }],
    unsupported: typeof window !== 'undefined' && window.__oldMc ? 'Minecraft 1.19.4 cannot open a world or server on start-up. This needs 1.20 or newer.' : null,
  }),
  files_list: ({ path }) => {
    const m = 1765000000
    const t = {
      '': [['config', 1], ['crash-reports', 1], ['logs', 1], ['mods', 1], ['saves', 1], ['installed.json', 0, 412], ['options.txt', 0, 1980]],
      config: [['sodium-options.json', 0, 640], ['lithium.properties', 0, 2210], ['fabric_loader_dependencies.json', 0, 88], ['iris.properties', 0, 390]],
      mods: [['sodium-fabric-0.6.2.jar', 0, 1500000, 1]],
      'crash-reports': [['crash-2025-12-01_18.22.04-client.txt', 0, 9120]],
      logs: [['latest.log', 0, 40220]],
      saves: [['New World', 1]],
    }[path]
    if (!t) throw 'That folder is not there.'
    return t.map(([name, dir, size = 0, bin]) => ({ name, dir: !!dir, size, modified: m, text: !dir && !bin }))
  },
  files_read: ({ path }) => {
    if (path === 'installed.json') return { path, text: '[]\n', size: 3, modified_ms: 1, read_only: 'Berger keeps this file itself.' }
    const body = path.endsWith('.json') ? '{\n  "quality": { "enable_clouds": true },\n  "advanced": { "cpu_render_ahead_limit": 3 }\n}\n' : path.startsWith('crash') ? '---- Minecraft Crash Report ----\n// Who set us up the TNT?\nDescription: Rendering overlay\n' : 'renderDistance:12\nmaxFps:120\nguiScale:2\n'
    return { path, text: body, size: body.length, modified_ms: 5, read_only: null }
  },
  files_write: ({ path }) => { if (typeof window !== 'undefined' && window.__stale) throw 'This file changed after you opened it. Close it and open it again so you do not overwrite the newer version.'; return null },
  files_versions: () => [['1765000100-x', 1765000100], ['1764990000-x', 1764990000]],
  files_read_version: () => 'renderDistance:8\nmaxFps:60\n',
  detect_java: () => [{ path: 'C:\\Program Files\\Eclipse Adoptium\\jdk-21\\bin\\java.exe', version: '21.0.5', managed: false }]
}


// Frame Cost previews. window.__fc picks what the pack looks like: 'empty' (no profile, no Probe) or the default full set.
const fcTick = (thread) => ({
  schema: 1, generated_at: 1765000000, pack_id: 'survival', kind: 'spark', source_name: 'spark-profile.json', thread: thread ?? 'Server thread',
  threads: [{ name: 'Server thread', ms: 58200, selected: !thread || thread === 'Server thread' }, { name: 'Render thread', ms: 21000, selected: thread === 'Render thread' }],
  samples: 11640, duration_s: 60, idle_share: 41.2,
  rows: [
    { id: 'lithium', title: 'Lithium', file: 'lithium-fabric-0.14.3.jar', share: 18.4, samples: 2142, confidence: 'ok', hot: [{ name: 'net.caffeinemc.mods.lithium.common.world.chunk.LithiumChunk.tick', ms: 4210.5 }, { name: 'net.caffeinemc.mods.lithium.common.entity.EntityMovement.update', ms: 2980.1 }] },
    { id: 'create', title: 'Create', file: 'create-fabric-6.0.jar', share: 14.9, samples: 1734, confidence: 'ok', hot: [{ name: 'com.simibubi.create.content.kinetics.KineticBlockEntity.tick', ms: 6800.2 }, { name: 'com.simibubi.create.foundation.blockEntity.SmartBlockEntity.tick', ms: 1202 }] },
    { id: 'ae2', title: 'Applied Energistics 2', file: 'ae2-15.0.jar', share: 9.1, samples: 1059, confidence: 'ok', hot: [{ name: 'appeng.me.service.GridServices.tick', ms: 5300 }] },
    { id: 'farmersdelight', title: "Farmer's Delight", file: 'farmersdelight-1.2.jar', share: 3.2, samples: 372, confidence: 'ok', hot: [{ name: 'vectorwing.farmersdelight.common.block.entity.CookingPotBlockEntity.tick', ms: 880.4 }] },
    { id: 'mapview', title: 'Map View', file: 'mapview-1.4.0.jar', share: 0.4, samples: 46, confidence: 'low', hot: [{ name: 'dev.mapview.Tracker.update', ms: 52 }] },
    { id: 'tinyutil', title: 'Tiny Util', file: 'tinyutil-1.0.jar', share: 0.1, samples: 11, confidence: 'low', hot: [] }
  ],
  groups: [{ name: 'Minecraft', share: 41.5, samples: 4830 }, { name: 'Mod loader and mixins', share: 6.1, samples: 710 }, { name: 'Java and libraries', share: 3.9, samples: 454 }, { name: 'Not matched to a mod', share: 2.4, samples: 279 }],
  footnote: 'Sampled over 60s of tick time only. This is not frame rate.', notes: []
})
const fcBench = () => ({
  schema: 1, generated_at: 1765000500, pack_id: 'survival', mc_version: '1.21.1', loader: 'fabric', world: 'Creative Build', render_distance: 12, label: 'measured fps',
  baseline: { label: 'Full pack', status: 'ok', error: null, passes: [], p50_ms: 12.98, p95_ms: 16.4, p99_ms: 21.7, fps_avg: 76.9 },
  isolations: [
    { file: 'create-fabric-6.0.jar', title: 'Create', delta_p95_ms: -3.9, gain_fps: 18.2, measure: { label: 'Without Create', status: 'ok', error: null, passes: [], p50_ms: 10.4, p95_ms: 12.5, p99_ms: 16.1, fps_avg: 95.1 } },
    { file: 'lithium-fabric-0.14.3.jar', title: 'Lithium', delta_p95_ms: 0.4, gain_fps: -1.4, measure: { label: 'Without Lithium', status: 'ok', error: null, passes: [], p50_ms: 13.2, p95_ms: 16.8, p99_ms: 22.0, fps_avg: 75.5 } },
    { file: 'ae2-15.0.jar', title: 'Applied Energistics 2', delta_p95_ms: 0, gain_fps: 0, measure: { label: 'Without Applied Energistics 2', status: 'failed', error: 'The game closed after 9 seconds with code 1 before it was measured. Another mod probably needs this one.', passes: [], p50_ms: 0, p95_ms: 0, p99_ms: 0, fps_avg: 0 } }
  ],
  notes: ['Applied Energistics 2 is probably needed by other mods, so the game would not start without it. It has no number.']
})
async function mockBench(id) {
  const w = typeof window !== 'undefined' ? window : {}
  const wait = (ms) => new Promise((r) => setTimeout(r, ms))
  const emit = (stage, message, done, total) => w.__emit?.('frame-cost-bench', { pack_id: id, stage, message, done, total })
  emit('copy', 'Copying the pack and the world', 0, 3)
  await wait(w.__fast ? 0 : 300)
  emit('baseline', 'Measuring the full pack', 1, 3)
  for (let i = 0; i < 20 && (w.__fcMode === 'hold'); i++) { if (w.__cancelled) { w.__cancelled = false; return { status: 'cancelled', report: null } } await wait(100) }
  await wait(w.__fast ? 0 : 300)
  emit('isolate', 'Measuring without Create', 2, 3)
  await wait(w.__fast ? 0 : 300)
  return { status: 'done', report: fcBench() }
}

// A fake upgrade for browser previews. window.__mockRun picks what happens: 'done' (default), 'fail' or 'hold' (waits for Cancel).
async function mockRun(id, target) {
  const w = typeof window !== 'undefined' ? window : {}
  const mode = w.__mockRun ?? 'done'
  const names = ['Preflight', 'Create Instance', 'Install Loader', 'Download Mods', 'Copy Assets', 'Backup & Copy Worlds', 'Verify & Health Check']
  const emit = (stage, state, message = '', done = 0, total = 0) => w.__emit?.('upgrade-run', { source_id: id, new_id: 'survival-1-21-4', stage, name: names[stage], state, done, total, message })
  const wait = (ms) => new Promise((r) => setTimeout(r, ms))
  for (let i = 0; i <= 6; i++) {
    if (mode === 'hold' && i === 3) {
      emit(3, 'running', 'Sodium', 94, 202)
      while (!w.__cancelled) await wait(50)
      w.__cancelled = false
      emit(3, 'cancelled', 'Cancelled.')
      return { new_id: 'survival-1-21-4', status: 'cancelled', report: null }
    }
    if (mode === 'fail' && i === 3) {
      emit(3, 'failed', '2 of 202 mods could not be downloaded.')
      throw '2 of 202 mods could not be downloaded: Sodium (checksum mismatch); Lithium (timed out). Run the upgrade again to retry just those.'
    }
    emit(i, 'done', ['Checked.', 'Created Survival (1.21.4).', 'fabric 0.16.9 is installed.', '202 mods downloaded and checked.', '3 resource packs, 1 shader packs, 41 config files copied.', '3 worlds backed up (1,204 files, checked) and copied.', '8 checks passed.'][i])
    await wait(w.__fast ? 0 : 150)
  }
  const plan = mockPlan(target, {})
  const s = plan.summary
  return {
    new_id: 'survival-1-21-4', status: 'done',
    report: {
      schema: 1, source: plan.source, new_pack: { id: 'survival-1-21-4', name: plan.target.new_name }, preview: s,
      outcome: { ready: s.ready, replaced: s.replaced, added: s.added, beta: s.beta, no_target: s.no_target, bundled: s.bundled, installed: s.ready + s.replaced + s.added },
      counts_match_preview: true,
      mods_skipped: plan.mods.filter((m) => ['no_target', 'beta'].includes(m.verdict)).map((m) => ({ title: m.title, verdict: m.verdict === 'beta' ? 'Beta' : 'NoTarget', reason: m.reason })),
      copied: {}, worlds: [{ name: 'Creative Build', files: 412, bytes: 88000000 }], world_backup: { path: 'C:\\Users\\you\\AppData\\Roaming\\berger-launcher\\upgrade-backups\\survival-1-21-4\\worlds.zip', verified: true },
      checks: Array.from({ length: 8 }, (_, i) => ({ name: 'Check ' + i, ok: true, detail: '' })), warnings: [], source_unchanged: true, test_launch: null
    }
  }
}

export async function call(cmd, args = {}) {
  if (inTauri) {
    const { invoke } = await import('@tauri-apps/api/core')
    return invoke(cmd, args)
  }
  return mock[cmd] ? mock[cmd](args) : null
}

// Events from Rust. In a plain browser, window.__emit(name, payload) fakes them for previews.
// Made-up play history for browser previews: a few evenings a week, more on weekends, three packs.
function mockSessions() {
  if (typeof window !== 'undefined' && window.__sessions === 'none') return []
  const out = []
  const now = Math.floor(Date.now() / 1000)
  let seed = 7
  const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647)
  for (let d = 80; d >= 0; d--) {
    const day = now - d * 86400
    const wd = new Date(day * 1000).getDay()
    if (rnd() < (wd === 0 || wd === 6 ? 0.85 : 0.45)) {
      const start = Math.floor(day / 86400) * 86400 + (wd === 0 || wd === 6 ? 15 : 19) * 3600 + Math.floor(rnd() * 3600)
      const pack = rnd() < 0.55 ? ['survival', 'Survival+'] : rnd() < 0.6 ? ['tech-pack', 'Tech Pack'] : ['cozy-farm', 'Cozy Farm']
      out.push({ pack: pack[0], name: pack[1], start, secs: Math.floor(1800 + rnd() * 9000) })
    }
  }
  return out
}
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
  ['cream', 'Cream', 0.045, 85, '#6B5538', '#F2E6CF'], ['bun', 'Bun gold', 0.14, 75, '#A8690F', '#E8A33D'], ['ketchup', 'Ketchup', 0.16, 30, '#B03A24', '#E0503A'], ['lettuce', 'Lettuce', 0.14, 135, '#3B7A1F', '#6FAE3B'], ['sky', 'Sky', 0.1, 235, '#2B5FB0', '#7DB6E8'],
  ['graphite', 'Graphite', 0.012, 260], ['cobalt', 'Cobalt', 0.15, 258], ['slate', 'Slate Blue', 0.07, 262], ['forest', 'Forest', 0.1, 152],
  ['sage', 'Sage', 0.05, 140], ['ochre', 'Ochre', 0.11, 82], ['terracotta', 'Terracotta', 0.12, 42], ['clay', 'Clay', 0.07, 58],
  ['plum', 'Plum', 0.1, 330], ['crimson', 'Crimson', 0.16, 20], ['teal', 'Teal', 0.09, 192], ['sand', 'Sand', 0.04, 88]
]

// The color a swatch shows for a preset, in whichever theme is on.
export function swatch(k) {
  const p = accents.find((a) => a[0] === k)
  if (!p) return 'transparent'
  return p[4] ? `light-dark(${p[4]},${p[5]})` : `oklch(var(--acc-l) ${p[2]} ${p[3]})`
}
// A preset name sets hue and chroma. A "#rrggbb" color is used as it is in both themes.
export function applyAccent(c) {
  const st = document.documentElement.style
  const p = accents.find((a) => a[0] === c)
  if (p) {
    st.removeProperty('--accent')
    st.setProperty('--accent-c', p[2])
    st.setProperty('--accent-h', p[3])
    // The brand accents carry a hand-picked color for each theme.
    if (p[4]) st.setProperty('--accent', `light-dark(${p[4]},${p[5]})`)
  } else if (/^#[0-9a-f]{3,8}$/i.test(c ?? '')) st.setProperty('--accent', c)
  look()
}
// Tells the background to redraw, because it is made from the theme and accent colors.
const look = () => { if (typeof window !== 'undefined') window.dispatchEvent(new Event('berger-look')) }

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
  look()
}
// The colors a person can change. Each has a name, a short note, and the value the theme ships with.
export const colorGroups = [
  { title: 'Backgrounds', items: [
    ['bg-base', 'Window', 'Behind everything', { light: '#EAE8E3', dark: '#181817' }],
    ['bg-sidebar', 'Sidebar', 'The left rail and the info strip', { light: '#E2DFD7', dark: '#131312' }],
    ['bg-raised', 'Cards', 'Panels and cards', { light: '#F4F2ED', dark: '#21201F' }],
    ['bg-overlay', 'Menus', 'Menus, tooltips and dialogs', { light: '#F9F8F5', dark: '#292826' }],
    ['bg-input', 'Inputs', 'Text boxes and drop-downs', { light: '#F9F8F5', dark: '#141413' }]
  ] },
  { title: 'Text', items: [
    ['text-1', 'Main text', 'Titles and body. Lines and hover shades follow it', { light: '#181817', dark: '#EAE8E3' }],
    ['text-2', 'Soft text', 'Hints and secondary text', { light: '#4E4C47', dark: '#A3A098' }],
    ['text-3', 'Faint text', 'Placeholders and disabled', { light: '#737069', dark: '#75726B' }]
  ] },
  { title: 'Buttons', items: [
    ['btn-primary-bg', 'Main button', 'The filled buttons', { light: '#181817', dark: '#F2E6CF' }],
    ['btn-primary-fg', 'Main button text', 'Text on the filled buttons', { light: '#F4F2ED', dark: '#2B1D14' }],
    ['play-bg', 'Play button', 'Always its own color, so it stands out', { light: '#F2E6CF', dark: '#F2E6CF' }],
    ['play-fg', 'Play button text', 'Text on the Play button', { light: '#2B1D14', dark: '#2B1D14' }]
  ] },
  { title: 'Status', items: [
    ['ok', 'Good', 'Ready, verified, done', { light: '#3B7A1F', dark: '#6FAE3B' }],
    ['warn', 'Warning', 'Needs a look', { light: '#9A6210', dark: '#E8A33D' }],
    ['bad', 'Problem', 'Errors and flagged files', { light: '#B83B26', dark: '#E0503A' }],
    ['info', 'Info', 'Known files and notes', { light: '#2563EB', dark: '#5B9BF8' }]
  ] }
]

// Your colors go in one style tag, after the built-in themes, so they win. Lines and hover shades are made from the text color.
export function applyColors(light = {}, dark = {}) {
  let el = document.getElementById('berger-colors')
  if (!el) { el = document.createElement('style'); el.id = 'berger-colors'; document.head.appendChild(el) }
  const block = (sel, c) => {
    const rows = Object.entries(c || {}).filter(([k, v]) => /^#[0-9a-f]{6}$/i.test(v) && colorGroups.some((g) => g.items.some((i) => i[0] === k))).map(([k, v]) => `--${k}:${v};`)
    if (c?.['text-1'] && /^#[0-9a-f]{6}$/i.test(c['text-1'])) {
      const t = c['text-1']
      const mix = (p) => `color-mix(in srgb,${t} ${p}%,transparent)`
      rows.push(`--bg-hover:${mix(5)};--bg-selected:${mix(9)};--line-faint:${mix(8)};--line:${mix(14)};--line-strong:${mix(26)};`)
    }
    return rows.length ? `${sel}{${rows.join('')}}` : ''
  }
  el.textContent = block(":root[data-theme='light']", light) + block(":root[data-theme='dark']", dark)
  look()
}

// Animations on or off. Off sets every transition to zero.
export function applyMotion(on) {
  document.documentElement.setAttribute('data-motion', on === false ? 'off' : 'on')
  try { localStorage.setItem('berger-motion', on === false ? 'off' : 'on') } catch {}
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

// The Berger burger badge cape. Capes are 64 by 32 pictures: the outside face is the 10 by 16 patch at (1, 1).
// It is drawn here, never uploaded. Mojang decides which capes other players see.
export const badgeColors = ['#2A2620', '#F2E6CF', '#C93F27', '#3F7D1D', '#2B3A67']
const BURGER = ['..bbbb..', '.bkbbkb.', 'bbbbbbbb', 'llllllll', 'yyyyyyyy', 'qqqqqqqq', 'qqqqqqqq', '.rrrrrr.', 'bbbbbbbb', '.bbbbbb.']
const BURGER_COLORS = { b: '#d9923a', k: '#f6d79a', l: '#6fae3b', y: '#f5c542', r: '#d9482e', q: '#6b3a1e' }
export function badgeCape(bg = badgeColors[0]) {
  if (typeof document === 'undefined') return ''
  const c = document.createElement('canvas')
  c.width = 64
  c.height = 32
  const x = c.getContext('2d')
  x.fillStyle = bg
  x.fillRect(0, 0, 64, 32)
  BURGER.forEach((row, j) => [...row].forEach((ch, i) => {
    if (!BURGER_COLORS[ch]) return
    x.fillStyle = BURGER_COLORS[ch]
    x.fillRect(2 + i, 4 + j, 1, 1) // centered on the 10 by 16 patch that starts at (1, 1)
  }))
  return c.toDataURL('image/png')
}

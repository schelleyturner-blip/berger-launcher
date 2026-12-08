//! Work out, for every mod in a pack, what it would become on a newer Minecraft. Reads from Modrinth, writes nothing.
//!
//! Order of work: identify each jar by hash, find the newest build for the target, apply the migration table,
//! check required dependencies (adding missing ones, blocking mods whose needs cannot be met), then offer
//! alternatives for anything with no target. The pack's loader is never changed.
use super::{
    migrations::{self, Migration},
    plan::{Alternative, Build, ModRow, ModVerdict, Options},
};
use crate::{
    modrinth::{Modrinth, ProjectInfo, Version},
    Result,
};
use futures::StreamExt;
use std::collections::{HashMap, HashSet};

/// One jar from the source pack, already read.
#[derive(Debug, Clone)]
pub struct Jar {
    pub file: String,
    pub enabled: bool,
    pub sha1: String,
    pub sha512: String,
    /// Jars found inside this one (META-INF/jarjar).
    pub nested: Vec<String>,
}

pub struct Cx<'a> {
    pub mr: &'a Modrinth,
    /// Loaders to ask Modrinth for. Quilt also takes Fabric builds.
    pub loaders: Vec<String>,
    pub pack_loader: String,
    pub source_mc: String,
    pub target: String,
    pub options: Options,
    pub migrations: Vec<Migration>,
    pub progress: &'a (dyn Fn(&str) + Sync),
}

pub struct Out {
    pub rows: Vec<ModRow>,
    pub notes: Vec<String>,
    /// Slugs of mods that will be in the new pack, for the shader check.
    pub slugs: HashSet<String>,
    pub titles: HashMap<String, String>,
}

pub fn build_of(v: &Version) -> Option<Build> {
    let f = v.primary_file()?;
    Some(Build { version_id: v.id.clone(), version_number: v.version_number.clone(), version_type: v.version_type.clone(), file_name: f.filename.clone(), url: f.url.clone(), sha512: f.hashes.get("sha512").cloned().unwrap_or_default(), size: f.size })
}

struct Work {
    row: ModRow,
    /// The build chosen for the target, kept whole so its dependencies can be read.
    version: Option<Version>,
}

fn blank(file: &str, enabled: bool, title: &str) -> ModRow {
    ModRow { file: file.into(), enabled, title: title.into(), project_id: None, slug: None, verdict: ModVerdict::NoTarget, reason: String::new(), from: None, to: None, blocked_by: None, needed_by: vec![], nested_in: None, alternatives: vec![], notes: vec![] }
}

fn newest_release(list: &[Version]) -> Option<&Version> {
    list.iter().find(|v| v.version_type == "release")
}

/// Will be in the new pack and is turned on, so its requirements count.
fn live(w: &Work) -> bool {
    resolved(w) && w.row.enabled
}

fn by_project(works: &[Work]) -> HashMap<String, usize> {
    works.iter().enumerate().filter_map(|(i, w)| w.row.project_id.clone().map(|p| (p, i))).collect()
}

/// Project ids of the required dependencies of a chosen build.
fn required(w: &Work, vproj: &HashMap<String, String>) -> Vec<String> {
    w.version
        .iter()
        .flat_map(|v| v.dependencies.iter())
        .filter(|d| d.dependency_type == "required")
        .filter_map(|d| d.project_id.clone().or_else(|| d.version_id.as_ref().and_then(|v| vproj.get(v).cloned())))
        .collect()
}

async fn fill_vproj(mr: &Modrinth, works: &[Work], vproj: &mut HashMap<String, String>) {
    let ids: Vec<String> = works
        .iter()
        .filter(|w| live(w))
        .filter_map(|w| w.version.as_ref())
        .flat_map(|v| v.dependencies.iter())
        .filter(|d| d.dependency_type == "required" && d.project_id.is_none())
        .filter_map(|d| d.version_id.clone())
        .filter(|v| !vproj.contains_key(v))
        .collect();
    for v in mr.versions_by_ids(&ids).await.unwrap_or_default() {
        vproj.insert(v.id, v.project_id);
    }
}

fn resolved(w: &Work) -> bool {
    matches!(w.row.verdict, ModVerdict::Ready | ModVerdict::Replaced | ModVerdict::Added)
}

async fn many<T, F, Fut>(items: Vec<T>, f: F) -> Vec<Fut::Output>
where
    F: Fn(T) -> Fut,
    Fut: std::future::Future,
{
    futures::stream::iter(items).map(f).buffer_unordered(6).collect().await
}

pub async fn resolve(cx: &Cx<'_>, jars: &[Jar]) -> Result<Out> {
    let (mr, target) = (cx.mr, cx.target.as_str());
    let mut notes = vec![];
    let tell = |s: &str| (cx.progress)(s);

    // 1. Who is each jar? SHA-512 first, then SHA-1 for older uploads.
    tell("Asking Modrinth what each mod is");
    let all512: Vec<String> = jars.iter().map(|j| j.sha512.clone()).collect();
    let by512 = mr.version_files(&all512, "sha512").await?;
    let missed: Vec<String> = jars.iter().filter(|j| !by512.contains_key(&j.sha512)).map(|j| j.sha1.clone()).collect();
    let by1 = mr.version_files(&missed, "sha1").await?;
    let source: Vec<Option<(Version, bool)>> = jars
        .iter()
        .map(|j| by512.get(&j.sha512).map(|v| (v.clone(), true)).or_else(|| by1.get(&j.sha1).map(|v| (v.clone(), false))))
        .collect();

    // 2. Names, slugs and categories for those projects.
    let mut ids: Vec<String> = source.iter().flatten().map(|(v, _)| v.project_id.clone()).collect();
    ids.sort();
    ids.dedup();
    let mut projects: HashMap<String, ProjectInfo> = HashMap::new();
    for chunk in ids.chunks(200) {
        for p in mr.projects(chunk).await? {
            projects.insert(p.id.clone(), p);
        }
    }
    let in_pack_slugs: HashSet<String> = projects.values().map(|p| p.slug.clone()).collect();

    // 3. The newest build for the target, asked for all at once.
    tell("Looking for builds for the new version");
    let (mut h512, mut h1) = (vec![], vec![]);
    for (j, s) in jars.iter().zip(&source) {
        match s {
            Some((_, true)) => h512.push(j.sha512.clone()),
            Some((_, false)) => h1.push(j.sha1.clone()),
            None => {}
        }
    }
    let mut latest = mr.latest_for_hashes(&h512, "sha512", &cx.loaders, target).await?;
    latest.extend(mr.latest_for_hashes(&h1, "sha1", &cx.loaders, target).await?);

    // 4. One verdict per jar.
    let migrations = &cx.migrations;
    let mut works: Vec<Work> = vec![];
    // Jars whose newest build is a beta: look for an older release before giving up.
    let mut beta_checks: Vec<(usize, String)> = vec![];
    // (index, project to look up) for picked and renamed replacements.
    let mut wants: Vec<(usize, String)> = vec![];
    for (j, s) in jars.iter().zip(&source) {
        let plain = j.file.trim_end_matches(".disabled").trim_end_matches(".jar").to_string();
        let mut row = blank(&j.file, j.enabled, &plain);
        let mut version = None;
        match s {
            None => {
                row.reason = format!("Berger cannot find this file on Modrinth, so it cannot look for a {target} build. It is probably a private or very old build. It would not be copied, because a jar made for {} will not load on {target}.", cx.source_mc);
            }
            Some((src, _)) => {
                let proj = projects.get(&src.project_id);
                row.title = proj.map(|p| p.title.clone()).unwrap_or(plain);
                row.project_id = Some(src.project_id.clone());
                row.slug = proj.map(|p| p.slug.clone());
                row.from = Some(src.version_number.clone());
                let hash = if s.as_ref().is_some_and(|(_, is512)| *is512) { &j.sha512 } else { &j.sha1 };
                let slug = row.slug.clone().unwrap_or_default();
                let mig = migrations::find(migrations, &slug, target);
                if let Some(pick) = cx.options.pick.get(&j.file) {
                    // The person chose a replacement. It is resolved after this loop.
                    row.verdict = ModVerdict::Replaced;
                    row.reason = "You picked a replacement for it.".to_string();
                    wants.push((works.len(), pick.clone()));
                } else if let Some(m) = mig.filter(|m| m.kind == "merged" && in_pack_slugs.contains(&m.into)) {
                    row.verdict = ModVerdict::Replaced;
                    row.reason = format!("{} {} is already in this pack, so {} is dropped.", m.reason, projects.values().find(|p| p.slug == m.into).map(|p| p.title.clone()).unwrap_or_else(|| m.into.clone()), row.title);
                } else if let Some(v) = latest.get(hash) {
                    if v.version_type == "release" {
                        row.verdict = ModVerdict::Ready;
                        row.reason = format!("{} is a release for {target}.", v.version_number);
                        version = Some(v.clone());
                    } else if src.version_type != "release" {
                        row.verdict = ModVerdict::Ready;
                        row.reason = format!("{} is a {} for {target}, like the {} you use now.", v.version_number, v.version_type, src.version_type);
                        version = Some(v.clone());
                    } else {
                        // Only a beta came back. An older release for the same version may still exist.
                        row.verdict = ModVerdict::Beta;
                        beta_checks.push((works.len(), src.project_id.clone()));
                        version = Some(v.clone());
                    }
                } else if let Some(m) = mig.filter(|m| m.kind == "renamed") {
                    row.verdict = ModVerdict::Replaced;
                    row.reason = format!("{} It continues as {}.", m.reason, m.into);
                    wants.push((works.len(), m.into.clone()));
                } else {
                    row.reason = format!("{} has no {} build for {target} on Modrinth yet.", row.title, cx.pack_loader);
                }
            }
        }
        works.push(Work { row, version });
    }

    // Older releases for jars whose newest build was a beta.
    let found = many(beta_checks.clone(), |(i, pid)| async move { (i, mr.versions_for(&pid, &cx.loaders, target).await) }).await;
    for (i, list) in found {
        let w = &mut works[i];
        let beta = w.version.take();
        match list.ok().as_deref().and_then(newest_release).cloned() {
            Some(rel) => {
                w.row.verdict = ModVerdict::Ready;
                w.row.reason = format!("{} is a release for {target}. (A newer beta exists.)", rel.version_number);
                w.version = Some(rel);
            }
            None => {
                let b = beta.expect("beta build kept");
                if cx.options.allow_beta.contains(&w.row.file) {
                    w.row.verdict = ModVerdict::Ready;
                    w.row.reason = format!("{} is a {} for {target}. You allowed it.", b.version_number, b.version_type);
                    w.version = Some(b);
                } else {
                    w.row.reason = format!("Only a {} exists for {target}: {}. Berger does not pick one unless you allow it, because you use a release now.", b.version_type, b.version_number);
                    w.row.to = build_of(&b);
                }
            }
        }
    }

    // Replacements: ones the person picked, and renames from the migration table.
    let got = many(wants, |(i, pid)| async move {
        let list = mr.versions_for(&pid, &cx.loaders, target).await;
        let info = mr.project(&pid).await;
        (i, pid, list, info)
    })
    .await;
    for (i, pid, list, info) in got {
        let w = &mut works[i];
        let title = info.as_ref().map(|p| p.title.clone()).unwrap_or_else(|_| pid.clone());
        match list.ok().as_deref().and_then(newest_release).cloned() {
            Some(v) => {
                w.row.reason = format!("{} {title} {} is a release for {target}.", w.row.reason, v.version_number);
                w.row.title = format!("{} → {title}", w.row.title);
                w.row.project_id = Some(v.project_id.clone());
                w.version = Some(v);
            }
            None => {
                w.row.verdict = ModVerdict::NoTarget;
                w.row.reason = format!("{title} was chosen as the replacement but has no {} build for {target} either.", cx.pack_loader);
            }
        }
    }

    // Mods the person asked to add.
    let mut user_added: HashSet<String> = HashSet::new();
    let have: HashSet<String> = works.iter().filter_map(|w| w.row.project_id.clone()).chain(in_pack_slugs.iter().cloned()).collect();
    let adds: Vec<String> = cx.options.add.iter().filter(|a| !have.contains(*a)).cloned().collect();
    let added = many(adds, |slug| async move {
        let list = mr.versions_for(&slug, &cx.loaders, target).await;
        let info = mr.project(&slug).await;
        (slug, list, info)
    })
    .await;
    for (slug, list, info) in added {
        match (list.ok().as_deref().and_then(newest_release).cloned(), info) {
            (Some(v), Ok(p)) => {
                if works.iter().any(|w| w.row.project_id.as_deref() == Some(p.id.as_str())) {
                    continue;
                }
                let mut row = blank("", true, &p.title);
                row.project_id = Some(p.id.clone());
                row.slug = Some(p.slug.clone());
                row.verdict = ModVerdict::Added;
                row.reason = format!("Added because you asked. {} is a release for {target}.", v.version_number);
                user_added.insert(p.id.clone());
                works.push(Work { row, version: Some(v) });
            }
            _ => notes.push(format!("Could not add {slug}: it has no {} build for {target}.", cx.pack_loader)),
        }
    }
    for w in &mut works {
        if resolved(w) {
            w.row.to = w.version.as_ref().and_then(build_of);
        }
    }

    // 5. Required dependencies: add what is missing, block what cannot be satisfied.
    tell("Checking what each mod needs");
    // Modrinth sometimes names a dependency only by version id. Learn which project each one belongs to.
    let mut vproj: HashMap<String, String> = HashMap::new();
    let mut unavailable: HashMap<String, String> = HashMap::new();
    for _round in 0..6 {
        fill_vproj(mr, &works, &mut vproj).await;
        let by_pid = by_project(&works);
        let mut missing: Vec<(String, Vec<String>)> = vec![];
        for w in works.iter().filter(|w| live(w)) {
            for pid in required(w, &vproj) {
                if by_pid.contains_key(&pid) || unavailable.contains_key(&pid) {
                    continue;
                }
                let who = if w.row.file.is_empty() { w.row.title.clone() } else { w.row.file.clone() };
                match missing.iter_mut().find(|(p, _)| *p == pid) {
                    Some((_, by)) => {
                        if !by.contains(&who) {
                            by.push(who)
                        }
                    }
                    None => missing.push((pid, vec![who])),
                }
            }
        }
        if missing.is_empty() {
            break;
        }
        let looked = many(missing, |(pid, by)| async move {
            let list = mr.versions_for(&pid, &cx.loaders, target).await;
            let info = mr.project(&pid).await;
            (pid, by, list, info)
        })
        .await;
        for (pid, by, list, info) in looked {
            let title = info.as_ref().map(|p| p.title.clone()).unwrap_or_else(|_| pid.clone());
            match list.ok().as_deref().and_then(newest_release).cloned() {
                Some(v) => {
                    let mut row = blank("", true, &title);
                    row.project_id = Some(v.project_id.clone());
                    row.slug = info.ok().map(|p| p.slug);
                    row.verdict = ModVerdict::Added;
                    row.needed_by = by.clone();
                    row.reason = format!("{title} {} is a release for {target}. It is needed by {}.", v.version_number, by.join(", "));
                    row.to = build_of(&v);
                    works.push(Work { row, version: Some(v) });
                }
                None => {
                    unavailable.insert(pid, title);
                }
            }
        }
    }
    fill_vproj(mr, &works, &mut vproj).await;
    let by_pid = by_project(&works);

    // Block mods whose needs cannot be met, until nothing changes. A blocked mod can block the ones that need it.
    loop {
        let mut changed = false;
        for i in 0..works.len() {
            if !live(&works[i]) {
                continue;
            }
            let block = required(&works[i], &vproj).into_iter().find_map(|pid| match by_pid.get(&pid) {
                Some(&j) if !resolved(&works[j]) => Some((works[j].row.title.clone(), works[j].row.verdict == ModVerdict::Beta)),
                Some(_) => None,
                None => unavailable.get(&pid).map(|t| (t.clone(), false)),
            });
            if let Some((dep, beta_only)) = block {
                let w = &mut works[i];
                let had = w.row.to.as_ref().map(|b| b.version_number.clone()).or_else(|| w.version.as_ref().map(|v| v.version_number.clone()));
                w.row.reason = format!(
                    "{}{} needs {dep}, which {} for {target}, so it cannot be ready.",
                    w.row.title,
                    had.map(|h| format!(" {h} exists for {target}, but it")).unwrap_or_default(),
                    if beta_only { "only has a beta" } else { "has no usable build" }
                );
                w.row.verdict = ModVerdict::NoTarget;
                w.row.blocked_by = Some(dep);
                w.row.to = None;
                w.version = None;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    // Added mods stay only while something that stays needs them (or you asked for them). Found by walking from the
    // mods that are in the pack now, since blocking a mod can leave the things it needed with no reason to be there.
    let mut keep: Vec<bool> = works.iter().map(|w| w.row.verdict != ModVerdict::Added || w.row.project_id.as_ref().is_some_and(|p| user_added.contains(p))).collect();
    let mut needers: HashMap<usize, Vec<String>> = HashMap::new();
    loop {
        let mut grew = false;
        for i in 0..works.len() {
            if !keep[i] || !live(&works[i]) {
                continue;
            }
            let who = if works[i].row.file.is_empty() { works[i].row.title.clone() } else { works[i].row.file.clone() };
            for pid in required(&works[i], &vproj) {
                if let Some(&j) = by_pid.get(&pid) {
                    let list = needers.entry(j).or_default();
                    if !list.contains(&who) {
                        list.push(who.clone());
                    }
                    if !keep[j] {
                        keep[j] = true;
                        grew = true;
                    }
                }
            }
        }
        if !grew {
            break;
        }
    }
    for (j, w) in works.iter_mut().enumerate() {
        if let Some(by) = needers.remove(&j) {
            if w.row.verdict == ModVerdict::Added && !by.is_empty() {
                w.row.needed_by = by.clone();
                w.row.reason = format!("{} {} is a release for {target}. It is needed by {}.", w.row.title, w.row.to.as_ref().map(|b| b.version_number.as_str()).unwrap_or(""), by.join(", "));
            }
        }
    }
    let mut idx = 0;
    works.retain(|_| {
        idx += 1;
        keep[idx - 1]
    });

    // Incompatibilities the mods themselves declare.
    let by_pid = by_project(&works);
    let mut incompat: Vec<(usize, String)> = vec![];
    for (i, w) in works.iter().enumerate().filter(|(_, w)| resolved(w)) {
        for d in w.version.iter().flat_map(|v| v.dependencies.iter()).filter(|d| d.dependency_type == "incompatible") {
            if let Some(&j) = d.project_id.as_ref().and_then(|p| by_pid.get(p)).filter(|j| resolved(&works[**j])) {
                incompat.push((i, works[j].row.title.clone()));
            }
        }
    }
    for (i, other) in incompat {
        works[i].row.notes.push(format!("It says it does not work with {other}, which is also in the pack."));
    }

    // 6. Alternatives for what has no target. Only offered, never applied.
    tell("Looking for alternatives to mods with no build");
    let skip_cat = ["fabric", "quilt", "forge", "neoforge", "modloader", "vanilla", "library"];
    let in_pack: HashSet<String> = works.iter().filter_map(|w| w.row.project_id.clone()).collect();
    let need_alts: Vec<(usize, String)> = works
        .iter()
        .enumerate()
        .filter(|(_, w)| w.row.verdict == ModVerdict::NoTarget && w.row.blocked_by.is_none())
        .filter_map(|(i, w)| w.row.project_id.as_ref().and_then(|p| projects.get(p)).and_then(|p| p.categories.iter().find(|c| !skip_cat.contains(&c.as_str())).cloned()).map(|c| (i, c)))
        .collect();
    let alts = many(need_alts, |(i, cat)| async move { (i, mr.alternatives(&cat, &cx.loaders, target, 6).await) }).await;
    for (i, hits) in alts {
        let own = works[i].row.project_id.clone();
        works[i].row.alternatives = hits.unwrap_or_default().into_iter().filter(|h| Some(&h.project_id) != own.as_ref() && !in_pack.contains(&h.project_id)).take(5).map(|h| Alternative { project_id: h.project_id, slug: h.slug, title: h.title, downloads: h.downloads }).collect();
    }

    // 7. Mods bundled inside other jars travel with them.
    let mut rows: Vec<ModRow> = vec![];
    let mut slugs: HashSet<String> = HashSet::new();
    let mut titles: HashMap<String, String> = HashMap::new();
    let nested: HashMap<&str, &Vec<String>> = jars.iter().map(|j| (j.file.as_str(), &j.nested)).collect();
    for w in works {
        if resolved(&w) {
            if let Some(s) = &w.row.slug {
                slugs.insert(s.clone());
            }
        }
        if let Some(p) = &w.row.project_id {
            titles.insert(p.clone(), w.row.title.clone());
        }
        let host = w.row.file.clone();
        rows.push(w.row);
        for n in nested.get(host.as_str()).into_iter().flat_map(|v| v.iter()) {
            let mut r = blank("", true, n);
            r.verdict = ModVerdict::Unchanged;
            r.nested_in = Some(host.clone());
            r.reason = format!("Bundled inside {host}, so it moves with that mod and is not downloaded on its own.");
            rows.push(r);
        }
    }
    if cx.pack_loader == "quilt" {
        notes.push("This is a Quilt pack. Where a mod has no Quilt build, its Fabric build is used, which Quilt runs. The pack stays Quilt.".into());
    }
    Ok(Out { rows, notes, slugs, titles })
}

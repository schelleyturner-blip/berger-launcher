//! Share a pack as a code, straight from one person to another. No server sits in between.
//!
//! A code is the pack's name, Minecraft version, loader and the exact Modrinth versions of everything in it,
//! squeezed into a line of text that fits in any chat. Your friend pastes it into Berger, sees what is inside, and installs it.
//! Files that are not on Modrinth cannot travel in a code, so they are listed by name for your friend to ask you for.
//!
//! A code can also carry a share number. If you turn on updates for a pack, each new code from it has the same number
//! with a higher revision. A friend who imported the pack can turn on "accept updates" for it, and then a newer code
//! shows what changed and applies it, after a backup. Both people have to opt in. Nothing happens on its own.
use crate::{
    auth, backup,
    content,
    download::{Progress, Report},
    install,
    instance::{Instance, ShareLink, ShareOut},
    modrinth::{ProjectInfo, Version},
    Core, Error, Result,
};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io::{Read, Write},
    path::Path,
};

pub const PREFIX: &str = "BERGER1:";
const MAX_UNPACKED: u64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Code {
    /// Pack name.
    pub n: String,
    /// Loader.
    pub l: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lv: Option<String>,
    /// Minecraft version.
    pub g: String,
    /// Share number, only when the sender allows updates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s: Option<String>,
    /// Revision of that share.
    #[serde(default)]
    pub r: u32,
    /// Modrinth version ids.
    pub m: Vec<String>,
    /// Files in the sender's pack that are not on Modrinth.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub o: Vec<String>,
}

fn bad() -> Error {
    Error::Other("That does not look like a Berger pack code. Copy the whole line your friend sent.".into())
}

pub fn encode(c: &Code) -> Result<String> {
    let json = serde_json::to_vec(c)?;
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(&json)?;
    Ok(format!("{PREFIX}{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(z.finish()?)))
}

fn id_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 24 && s.chars().all(|c| c.is_ascii_alphanumeric())
}

pub fn decode(text: &str) -> Result<Code> {
    let t: String = text.split_whitespace().collect();
    let body = t.strip_prefix(PREFIX).ok_or_else(bad)?;
    let packed = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(body).map_err(|_| bad())?;
    let mut json = Vec::new();
    flate2::read::DeflateDecoder::new(&packed[..]).take(MAX_UNPACKED).read_to_end(&mut json).map_err(|_| bad())?;
    let c: Code = serde_json::from_slice(&json).map_err(|_| bad())?;
    // Everything below ends up in a web address or a folder name, so it is checked before anything uses it.
    let loaders = ["vanilla", "fabric", "quilt", "forge", "neoforge"];
    let version_ok = !c.g.is_empty() && c.g.len() <= 32 && c.g.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'));
    if !loaders.contains(&c.l.as_str()) || !version_ok || c.m.len() > 2000 || c.m.iter().any(|m| !id_ok(m)) || c.s.as_deref().is_some_and(|s| !id_ok(s)) || c.n.len() > 120 {
        return Err(bad());
    }
    Ok(c)
}

/// One mod, pack or shader as the pack has it now.
#[derive(Debug, Clone, PartialEq)]
pub struct Have {
    pub project: String,
    pub version: String,
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    /// "add", "update", "remove" or "skip"
    pub kind: &'static str,
    pub project: String,
    pub version: Option<String>,
    pub from: Option<String>,
    pub why: Option<String>,
    /// The person had turned this one off, and `keep` says to leave it off.
    pub was_off: bool,
}

fn step(kind: &'static str, project: &str, version: Option<&str>, from: Option<&str>, why: Option<&str>, was_off: bool) -> Step {
    Step { kind, project: project.into(), version: version.map(Into::into), from: from.map(Into::into), why: why.map(Into::into), was_off }
}

/// What it takes to turn a pack into the new code. `base` is what the last code gave, `new` is what this one gives,
/// `have` is what the pack holds now. With `keep`, what the person did by hand is left alone: mods they added stay,
/// mods they removed stay gone, and mods they turned off stay off. Without it the pack ends up exactly like the code.
pub fn plan(base: &[(String, String)], new: &[(String, String)], have: &[Have], keep: bool) -> Vec<Step> {
    let base_set: HashSet<&str> = base.iter().map(|(p, _)| p.as_str()).collect();
    let new_set: HashSet<&str> = new.iter().map(|(p, _)| p.as_str()).collect();
    let have_map: HashMap<&str, &Have> = have.iter().map(|h| (h.project.as_str(), h)).collect();
    let mut out = vec![];
    for (p, v) in new {
        match have_map.get(p.as_str()) {
            Some(h) if h.version == *v => {}
            Some(h) => out.push(step("update", p, Some(v), Some(&h.version), None, keep && !h.on)),
            None if keep && base_set.contains(p.as_str()) => out.push(step("skip", p, Some(v), None, Some("You removed this one, so it stays removed."), false)),
            None => out.push(step("add", p, Some(v), None, None, false)),
        }
    }
    for h in have {
        if new_set.contains(h.project.as_str()) {
            continue;
        }
        if base_set.contains(h.project.as_str()) {
            out.push(step("remove", &h.project, None, Some(&h.version), Some("The sender dropped it."), false));
        } else if !keep {
            out.push(step("remove", &h.project, None, Some(&h.version), Some("It is not in the shared pack."), false));
        }
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub project: String,
    pub version: String,
    pub title: String,
    pub number: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Change {
    pub kind: &'static str,
    pub title: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub why: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub pack: String,
    pub pack_name: String,
    pub accept: bool,
    pub from_rev: u32,
    pub to_rev: u32,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    pub name: String,
    pub loader: String,
    pub mc_version: String,
    pub mods: Vec<Entry>,
    /// Files the sender has that are not on Modrinth. Ask them for these.
    pub others: Vec<String>,
    /// Versions Modrinth did not know, so they cannot be installed.
    pub missing: usize,
    /// Set when the code is a newer version of a pack you already have.
    pub update: Option<UpdateInfo>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Applied {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub skipped: usize,
    pub failed: Vec<String>,
}

fn chunks(ids: Vec<String>) -> Vec<Vec<String>> {
    ids.chunks(100).map(<[String]>::to_vec).collect()
}

impl Core {
    /// Look up versions and project names for a list of version ids, in as few requests as possible.
    async fn resolve(&self, ids: &[String]) -> Result<(HashMap<String, Version>, HashMap<String, ProjectInfo>)> {
        let mut versions = HashMap::new();
        for part in chunks(ids.to_vec()) {
            for v in self.modrinth.versions_by_ids(&part).await? {
                versions.insert(v.id.clone(), v);
            }
        }
        let projects: Vec<String> = versions.values().map(|v| v.project_id.clone()).collect::<HashSet<_>>().into_iter().collect();
        let mut infos = HashMap::new();
        for part in chunks(projects) {
            for p in self.modrinth.projects(&part).await? {
                infos.insert(p.id.clone(), p);
            }
        }
        Ok((versions, infos))
    }

    /// What the pack holds now, taken from the records Berger keeps.
    fn have(&self, dir: &Path) -> Vec<(Have, install::Record)> {
        install::load(dir)
            .into_iter()
            .filter_map(|r| install::on_disk(dir, &r).map(|(_, on)| (Have { project: r.project_id.clone(), version: r.version_id.clone(), on }, r)))
            .collect()
    }

    /// Make a code for a pack. With `updates`, the code carries a share number so a friend can take later changes.
    pub fn share_export(&self, id: &str, updates: bool) -> Result<String> {
        let mut inst = self.instances.get(id)?;
        let dir = self.instances.dir(id)?;
        let have = self.have(&dir);
        let mut m: Vec<String> = have.iter().filter(|(h, _)| h.on).map(|(h, _)| h.version.clone()).collect();
        if m.is_empty() {
            return Err(Error::Other("This pack has nothing from Modrinth to share yet. Add some mods first.".into()));
        }
        let known: HashSet<String> = have.iter().filter(|(h, _)| h.on).map(|(_, r)| r.file.clone()).collect();
        let mut o: Vec<String> = std::fs::read_dir(dir.join("mods"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".jar") && !known.contains(n))
            .collect();
        o.sort();
        let (mut s, mut r) = (None, 0);
        if updates {
            let mut sorted = m.clone();
            sorted.sort();
            let out = match inst.share_out.take() {
                Some(old) if old.last == sorted => old,
                Some(old) => ShareOut { id: old.id, rev: old.rev + 1, last: sorted },
                None => {
                    let seed = format!("{}{}{}", inst.id, auth::now(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0));
                    ShareOut { id: crate::modrinth::sha1_hex(seed.as_bytes())[..12].to_owned(), rev: 1, last: sorted }
                }
            };
            (s, r) = (Some(out.id.clone()), out.rev);
            inst.share_out = Some(out);
            self.instances.save(&inst)?;
        }
        m.sort();
        encode(&Code { n: inst.name.clone(), l: inst.loader.clone(), lv: inst.loader_version.clone(), g: inst.mc_version.clone(), s, r, m, o })
    }

    fn linked_pack(&self, c: &Code) -> Option<Instance> {
        let id = c.s.as_deref()?;
        self.instances.list().ok()?.into_iter().find(|i| i.link.as_ref().is_some_and(|l| l.share_id == id))
    }

    /// What a code holds, and for a newer code of a pack you already have, what would change.
    pub async fn share_preview(&self, text: &str) -> Result<Preview> {
        let c = decode(text)?;
        let (versions, infos) = self.resolve(&c.m).await?;
        let title = |project: &str| infos.get(project).map(|p| p.title.clone()).unwrap_or_else(|| project.to_owned());
        let mods: Vec<Entry> = c
            .m
            .iter()
            .filter_map(|id| versions.get(id))
            .map(|v| Entry { project: v.project_id.clone(), version: v.id.clone(), title: title(&v.project_id), number: v.version_number.clone() })
            .collect();
        let missing = c.m.len() - mods.len();
        let mut update = None;
        if let Some(pack) = self.linked_pack(&c) {
            let link = pack.link.clone().unwrap_or_else(|| ShareLink { share_id: String::new(), rev: 0, accept_updates: false, base: vec![] });
            if c.r > link.rev {
                let dir = self.instances.dir(&pack.id)?;
                let have = self.have(&dir);
                let keep = self.settings.get().keep_tweaks;
                let new: Vec<(String, String)> = mods.iter().map(|e| (e.project.clone(), e.version.clone())).collect();
                let steps = plan(&link.base, &new, &have.iter().map(|(h, _)| h.clone()).collect::<Vec<_>>(), keep);
                let names: HashMap<String, (String, String)> = have.iter().map(|(h, r)| (h.project.clone(), (r.title.clone(), r.version_number.clone()))).collect();
                let numbers: HashMap<&str, &str> = mods.iter().map(|e| (e.project.as_str(), e.number.as_str())).collect();
                let changes = steps
                    .iter()
                    .map(|s| {
                        let old = names.get(&s.project);
                        Change {
                            kind: s.kind,
                            title: old.map(|o| o.0.clone()).unwrap_or_else(|| title(&s.project)),
                            from: old.map(|o| o.1.clone()),
                            to: numbers.get(s.project.as_str()).map(|n| (*n).to_owned()),
                            why: s.why.clone(),
                        }
                    })
                    .collect();
                update = Some(UpdateInfo { pack: pack.id.clone(), pack_name: pack.name.clone(), accept: link.accept_updates, from_rev: link.rev, to_rev: c.r, changes });
            }
        }
        Ok(Preview { name: c.n, loader: c.l, mc_version: c.g, mods, others: c.o, missing, update })
    }

    /// Step 1 of installing from a code: make the pack. The mods come in `share_finish`.
    pub fn share_begin(&self, text: &str) -> Result<Instance> {
        let c = decode(text)?;
        if let Some(have) = self.linked_pack(&c) {
            return Err(Error::Other(format!("You already have this pack as \"{}\". Open it to take the update instead.", have.name)));
        }
        let name = if c.n.trim().is_empty() { "Shared pack" } else { c.n.trim() };
        let mut inst = self.instances.create(name, &c.l, &c.g)?;
        inst.loader_version = c.lv.clone();
        if let Some(s) = &c.s {
            inst.link = Some(ShareLink { share_id: s.clone(), rev: c.r, accept_updates: false, base: vec![] });
        }
        self.instances.save(&inst)?;
        Ok(inst)
    }

    /// Step 2: the game, then every mod in the code. A mod that fails does not stop the rest; it is written in the pack's notes.
    pub async fn share_finish(&self, id: &str, text: &str, report: &Report) -> Result<()> {
        let c = decode(text)?;
        self.install_game(id, report).await?;
        let (versions, infos) = self.resolve(&c.m).await?;
        let mut inst = self.instances.get(id)?;
        let dir = self.instances.dir(id)?;
        let (mut failed, mut got) = (vec![], vec![]);
        for (n, vid) in c.m.iter().enumerate() {
            report(Progress { stage: "Mods".into(), done: n as u64, total: c.m.len() as u64 });
            let Some(v) = versions.get(vid) else {
                failed.push(vid.clone());
                continue;
            };
            let Some(info) = infos.get(&v.project_id) else {
                failed.push(vid.clone());
                continue;
            };
            match install::install_fetched(&self.modrinth, &self.http, &inst, &dir, v, info).await {
                Ok(_) => got.push((v.project_id.clone(), v.id.clone())),
                Err(_) => failed.push(info.title.clone()),
            }
        }
        report(Progress { stage: "Mods".into(), done: c.m.len() as u64, total: c.m.len() as u64 });
        if let Some(l) = inst.link.as_mut() {
            l.base = got;
        }
        let mut notes = vec![];
        if !failed.is_empty() {
            notes.push(format!("These could not be installed from the share code: {}.", failed.join(", ")));
        }
        if !c.o.is_empty() {
            notes.push(format!("Ask the sender for these files, they are not on Modrinth: {}.", c.o.join(", ")));
        }
        if !notes.is_empty() {
            inst.notes = notes.join("\n");
        }
        self.instances.save(&inst)
    }

    /// Turn a pack's share code into changes on a pack you already have. Needs "accept updates" to be on for that pack.
    pub async fn share_apply(&self, pack_id: &str, text: &str, report: &Report) -> Result<Applied> {
        let c = decode(text)?;
        let mut inst = self.instances.get(pack_id)?;
        let link = inst.link.clone().filter(|l| Some(l.share_id.as_str()) == c.s.as_deref()).ok_or_else(|| Error::Other("This code is not an update for that pack.".into()))?;
        if !link.accept_updates {
            return Err(Error::Other("Turn on \"Accept updates\" for this pack first. Updates only apply when you allow them.".into()));
        }
        if c.r <= link.rev {
            return Err(Error::Other("This pack is already up to date with that code.".into()));
        }
        if c.g != inst.mc_version || c.l != inst.loader {
            return Err(Error::Other(format!("This update is for {} on {}, but your pack is {} on {}. Install it as a new pack instead.", c.l, c.g, inst.loader, inst.mc_version)));
        }
        let dir = self.instances.dir(pack_id)?;
        backup::create(&dir, "before shared pack update", self.settings.get().max_backups, true)?;

        let (versions, infos) = self.resolve(&c.m).await?;
        let new: Vec<(String, String)> = c.m.iter().filter_map(|id| versions.get(id)).map(|v| (v.project_id.clone(), v.id.clone())).collect();
        let have = self.have(&dir);
        let steps = plan(&link.base, &new, &have.iter().map(|(h, _)| h.clone()).collect::<Vec<_>>(), self.settings.get().keep_tweaks);
        let mut out = Applied::default();
        let total = steps.len() as u64;
        for (n, s) in steps.iter().enumerate() {
            report(Progress { stage: "Updating the pack".into(), done: n as u64, total });
            match s.kind {
                "remove" => {
                    let mut records = install::load(&dir);
                    if let Some(r) = records.iter().find(|r| r.project_id == s.project).cloned() {
                        if let Some((p, _)) = install::on_disk(&dir, &r) {
                            let _ = std::fs::remove_file(p);
                        }
                        records.retain(|x| x.project_id != s.project);
                        install::save(&dir, &records)?;
                        out.removed += 1;
                    }
                }
                "skip" => out.skipped += 1,
                _ => {
                    let (Some(v), Some(info)) = (s.version.as_ref().and_then(|v| versions.get(v)), s.version.as_ref().and_then(|v| versions.get(v)).and_then(|v| infos.get(&v.project_id))) else {
                        out.failed.push(s.project.clone());
                        continue;
                    };
                    match install::install_fetched(&self.modrinth, &self.http, &inst, &dir, v, info).await {
                        Ok(rec) => {
                            if s.was_off {
                                let _ = content::toggle(&dir, rec.kind, &rec.file);
                            }
                            if s.kind == "add" { out.added += 1 } else { out.updated += 1 }
                        }
                        Err(_) => out.failed.push(info.title.clone()),
                    }
                }
            }
        }
        report(Progress { stage: "Updating the pack".into(), done: total, total });
        if let Some(l) = inst.link.as_mut() {
            l.rev = c.r;
            l.base = new;
        }
        self.instances.save(&inst)?;
        Ok(out)
    }

    pub fn set_accept_updates(&self, pack_id: &str, on: bool) -> Result<()> {
        let mut inst = self.instances.get(pack_id)?;
        let link = inst.link.as_mut().ok_or_else(|| Error::Other("This pack did not come from a share code.".into()))?;
        link.accept_updates = on;
        self.instances.save(&inst)
    }

    pub fn set_game_sync(&self, pack_id: &str, share: bool) -> Result<()> {
        let mut inst = self.instances.get(pack_id)?;
        inst.no_game_sync = !share;
        self.instances.save(&inst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter().map(|(a, b)| ((*a).into(), (*b).into())).collect()
    }
    fn have(p: &str, v: &str, on: bool) -> Have {
        Have { project: p.into(), version: v.into(), on }
    }
    fn code() -> Code {
        Code { n: "Survival".into(), l: "fabric".into(), lv: Some("0.16.9".into()), g: "1.21.1".into(), s: Some("abc123def456".into()), r: 3, m: vec!["AAAAAAAA".into(), "BBBBBBBB".into()], o: vec!["custom.jar".into()] }
    }

    #[test]
    fn a_code_survives_a_round_trip_and_whitespace() {
        let text = encode(&code()).unwrap();
        assert!(text.starts_with(PREFIX));
        let spaced = format!("  {}\n{}  ", &text[..20], &text[20..]);
        assert_eq!(decode(&spaced).unwrap(), code());
    }

    #[test]
    fn two_hundred_mods_still_fit_in_a_chat_message() {
        let mut c = code();
        c.m = (0..200u64).map(|i| format!("{:08x}", i.wrapping_mul(2654435761) % 0xFFFFFFFF)).collect();
        assert!(encode(&c).unwrap().len() < 2200);
    }

    #[test]
    fn junk_and_hostile_codes_are_refused() {
        assert!(decode("hello").is_err());
        assert!(decode("BERGER1:@@@@").is_err());
        let mut c = code();
        c.m = vec!["../../etc".into()];
        assert!(decode(&encode(&c).unwrap()).is_err());
        let mut c = code();
        c.l = "evil".into();
        assert!(decode(&encode(&c).unwrap()).is_err());
        let mut c = code();
        c.g = "1.21/../x".into();
        assert!(decode(&encode(&c).unwrap()).is_err());
    }

    #[test]
    fn an_update_adds_updates_and_removes() {
        let base = pairs(&[("a", "a1"), ("b", "b1"), ("c", "c1")]);
        let new = pairs(&[("a", "a2"), ("b", "b1"), ("d", "d1")]);
        let have = [have("a", "a1", true), have("b", "b1", true), have("c", "c1", true)];
        let p = plan(&base, &new, &have, false);
        let kinds: Vec<_> = p.iter().map(|s| (s.kind, s.project.as_str())).collect();
        assert_eq!(kinds, [("update", "a"), ("add", "d"), ("remove", "c")]);
    }

    #[test]
    fn keeping_tweaks_leaves_your_own_choices_alone() {
        let base = pairs(&[("a", "a1"), ("b", "b1"), ("c", "c1")]);
        let new = pairs(&[("a", "a2"), ("b", "b2"), ("c", "c1"), ("d", "d1")]);
        // You removed b, turned a off, and added your own mod z.
        let have = [have("a", "a1", false), have("c", "c1", true), have("z", "z1", true)];
        let p = plan(&base, &new, &have, true);
        let a = p.iter().find(|s| s.project == "a").unwrap();
        assert!(a.kind == "update" && a.was_off, "an off mod gets the new version and goes back off");
        assert_eq!(p.iter().find(|s| s.project == "b").unwrap().kind, "skip");
        assert_eq!(p.iter().find(|s| s.project == "d").unwrap().kind, "add");
        assert!(p.iter().all(|s| s.project != "z"), "your own mod stays");
    }

    #[test]
    fn without_keeping_the_pack_becomes_exactly_the_code() {
        let base = pairs(&[("a", "a1"), ("b", "b1")]);
        let new = pairs(&[("a", "a1"), ("b", "b1")]);
        let have = [have("a", "a1", true), have("z", "z1", true)];
        let p = plan(&base, &new, &have, false);
        let kinds: Vec<_> = p.iter().map(|s| (s.kind, s.project.as_str())).collect();
        assert_eq!(kinds, [("add", "b"), ("remove", "z")]);
    }
}

//! Export Plan: upgrade-plan.json and upgrade-plan.md. Written outside the source pack, which is never touched.
use super::plan::{AssetRow, Level, ModVerdict, Plan};
use crate::Result;
use std::{fmt::Write as _, fs, path::{Path, PathBuf}};

fn level_word(l: Level) -> &'static str {
    match l {
        Level::Ready => "Ready",
        Level::Caution => "Caution",
        Level::Problem => "Problem",
        Level::Unchecked => "Not checked",
    }
}

fn verdict_word(v: ModVerdict) -> &'static str {
    match v {
        ModVerdict::Ready => "Ready",
        ModVerdict::Beta => "Beta only",
        ModVerdict::Replaced => "Replaced",
        ModVerdict::Added => "Added",
        ModVerdict::Unchanged => "Unchanged",
        ModVerdict::NoTarget => "No target",
    }
}

fn section(out: &mut String, title: &str, rows: &[AssetRow]) {
    if rows.is_empty() {
        return;
    }
    let _ = writeln!(out, "\n## {title}\n");
    for r in rows {
        let _ = writeln!(out, "- **{}** ({}): {}", r.name, level_word(r.level), r.reason);
        for d in &r.details {
            let _ = writeln!(out, "  - {d}");
        }
    }
}

pub fn markdown(p: &Plan) -> String {
    let s = &p.summary;
    let mut o = String::new();
    let _ = writeln!(o, "# Upgrade plan: {} to Minecraft {}\n", p.source.name, p.target.mc_version);
    let _ = writeln!(o, "{} of {} mods ready ({}%). The new pack would be called \"{}\". The original pack is not changed.\n", s.ready + s.replaced, s.mods, p.readiness, p.target.new_name);
    let _ = writeln!(o, "| Ready | Replaced | Beta only | No target | Added | Bundled | Affected servers |\n|---|---|---|---|---|---|---|\n| {} | {} | {} | {} | {} | {} | {} |", s.ready, s.replaced, s.beta, s.no_target, s.added, s.bundled, s.affected_servers);
    for n in &p.notes {
        let _ = writeln!(o, "\n> {n}");
    }
    let _ = writeln!(o, "\n## Mods\n");
    for m in &p.mods {
        let to = m.to.as_ref().map(|b| format!(" to {}", b.version_number)).unwrap_or_default();
        let _ = writeln!(o, "- **{}** ({}{}): {}", m.title, verdict_word(m.verdict), to, m.reason);
        for n in &m.notes {
            let _ = writeln!(o, "  - {n}");
        }
        for a in &m.alternatives {
            let _ = writeln!(o, "  - Alternative: {} ({} downloads)", a.title, a.downloads);
        }
    }
    section(&mut o, "Resource packs", &p.resource_packs);
    section(&mut o, "Shaders", &p.shaders);
    section(&mut o, "Worlds", &p.worlds);
    let _ = writeln!(o, "\n## Server list\n");
    for r in &p.servers {
        let _ = writeln!(o, "- **{}** ({}): {}", r.name, level_word(r.level), r.reason);
    }
    section(&mut o, "Settings and other files", &p.settings);
    o
}

/// Both files go in one new folder under `root`, named after the pack and target. Returns the folder.
pub fn write(p: &Plan, root: &Path) -> Result<PathBuf> {
    let safe: String = p.target.new_name.chars().map(|c| if c.is_alphanumeric() || " ._-".contains(c) { c } else { '-' }).collect();
    let dir = root.join("exports").join(format!("upgrade-plan {safe}"));
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("upgrade-plan.json"), serde_json::to_vec_pretty(p)?)?;
    fs::write(dir.join("upgrade-plan.md"), markdown(p))?;
    Ok(dir)
}

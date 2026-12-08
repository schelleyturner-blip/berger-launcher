//! Upgrade Center logic: for each mod in a pack, can it move to a new Minecraft version?

use crate::modrinth::Version;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// A release build exists for the target version.
    Ready,
    /// Only a beta or alpha build exists.
    Beta,
    /// Nothing for the target version yet.
    Waiting,
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub file: String,
    pub status: Status,
    /// Version the mod would update to, if any.
    pub to: Option<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct Summary {
    pub ready: usize,
    pub beta: usize,
    pub waiting: usize,
}

/// `jars` is (filename, sha1) for each mod. `found` is what Modrinth returned
/// for the target version, keyed by sha1.
pub fn classify(jars: &[(String, String)], found: &HashMap<String, Version>) -> Vec<Row> {
    jars.iter()
        .map(|(file, hash)| {
            let hit = found.get(hash);
            let status = match hit.map(|v| v.version_type.as_str()) {
                Some("release") => Status::Ready,
                Some(_) => Status::Beta,
                None => Status::Waiting,
            };
            Row { file: file.clone(), status, to: hit.map(|v| v.version_number.clone()) }
        })
        .collect()
}

pub fn summarize(rows: &[Row]) -> Summary {
    rows.iter().fold(Summary::default(), |mut s, r| {
        match r.status {
            Status::Ready => s.ready += 1,
            Status::Beta => s.beta += 1,
            Status::Waiting => s.waiting += 1,
        }
        s
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ver(kind: &str, num: &str) -> Version {
        Version {
            id: "id".into(),
            project_id: "p".into(),
            version_number: num.into(),
            version_type: kind.into(),
            game_versions: vec![],
            loaders: vec![],
            files: vec![],
            dependencies: vec![],
            ..Default::default()
        }
    }

    #[test]
    fn sorts_mods_into_three_buckets() {
        let jars = vec![
            ("a.jar".to_string(), "h1".to_string()),
            ("b.jar".to_string(), "h2".to_string()),
            ("c.jar".to_string(), "h3".to_string()),
        ];
        let found = HashMap::from([
            ("h1".to_string(), ver("release", "2.0")),
            ("h2".to_string(), ver("beta", "3.0-beta.1")),
        ]);
        let rows = classify(&jars, &found);
        assert_eq!(rows[0].status, Status::Ready);
        assert_eq!(rows[1].status, Status::Beta);
        assert_eq!(rows[2].status, Status::Waiting);
        assert_eq!(rows[2].to, None);
        let s = summarize(&rows);
        assert_eq!((s.ready, s.beta, s.waiting), (1, 1, 1));
    }
}

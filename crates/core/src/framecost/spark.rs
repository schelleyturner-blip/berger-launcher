//! Reading Spark profiler data into a plain call tree. Spark gives out the same data two ways: JSON (from a viewer
//! link with `?raw=1&full=true`) and the binary `.sparkprofile` (protobuf). Both come out as [`Profile`].
use crate::{Error, Result};
use serde_json::Value;
use std::collections::HashMap;

/// One stack frame with the time spent in it and everything below it.
#[derive(Debug, Clone, Default)]
pub struct Node {
    pub class: String,
    pub method: String,
    /// Milliseconds in this frame and below, over the whole profile.
    pub total: f64,
    pub refs: Vec<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct Thread {
    pub name: String,
    pub nodes: Vec<Node>,
    pub roots: Vec<usize>,
}

impl Thread {
    /// Milliseconds sampled on this thread.
    pub fn total(&self) -> f64 {
        self.roots.iter().filter_map(|r| self.nodes.get(*r)).map(|n| n.total).sum()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Profile {
    pub threads: Vec<Thread>,
    /// Microseconds between samples.
    pub interval_us: u64,
    /// Which mod or plugin Spark says a class came from, when it says.
    pub class_sources: HashMap<String, String>,
    pub start_ms: Option<i64>,
    pub end_ms: Option<i64>,
}

fn bad(why: &str) -> Error {
    Error::Other(format!("This is not a Spark profile Berger can read: {why}"))
}

/// Work out what kind of file this is and read it.
pub fn parse(bytes: &[u8]) -> Result<Profile> {
    let first = bytes.iter().find(|b| !b.is_ascii_whitespace()).copied();
    match first {
        Some(b'{') => from_json(&serde_json::from_slice(bytes)?),
        Some(_) => from_proto(bytes),
        None => Err(bad("the file is empty.")),
    }
}

// ---- JSON ----

fn key<'a>(v: &'a Value, camel: &str, snake: &str) -> Option<&'a Value> {
    v.get(camel).or_else(|| v.get(snake))
}

fn nums(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).sum()).unwrap_or(0.0)
}

fn refs(v: Option<&Value>) -> Vec<usize> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect()).unwrap_or_default()
}

pub fn from_json(v: &Value) -> Result<Profile> {
    let threads = v.get("threads").and_then(Value::as_array).ok_or_else(|| bad("it has no threads. Use a sampler (profiler) export, not a heap or health report."))?;
    let mut p = Profile { interval_us: 4000, ..Default::default() };
    if let Some(m) = v.get("metadata") {
        if let Some(i) = m.get("interval").and_then(Value::as_u64).filter(|i| *i > 0) {
            p.interval_us = i;
        }
        p.start_ms = key(m, "startTime", "start_time").and_then(Value::as_i64);
        p.end_ms = key(m, "endTime", "end_time").and_then(Value::as_i64);
    }
    if let Some(m) = key(v, "classSources", "class_sources").and_then(Value::as_object) {
        p.class_sources = m.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned()))).collect();
    }
    for t in threads {
        let nodes: Vec<Node> = t
            .get("children")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|n| Node {
                        class: key(n, "className", "class_name").and_then(Value::as_str).unwrap_or("").into(),
                        method: key(n, "methodName", "method_name").and_then(Value::as_str).unwrap_or("").into(),
                        total: nums(n.get("times")),
                        refs: refs(key(n, "childrenRefs", "children_refs")),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let roots = refs(key(t, "childrenRefs", "children_refs"));
        p.threads.push(finish(Thread { name: t.get("name").and_then(Value::as_str).unwrap_or("").into(), nodes, roots }));
    }
    Ok(p)
}

/// If the file did not say which frames are at the top, they are the ones nothing else points to.
fn finish(mut t: Thread) -> Thread {
    let n = t.nodes.len();
    if t.roots.is_empty() {
        let mut seen = vec![false; n];
        for node in &t.nodes {
            for r in &node.refs {
                if *r < n {
                    seen[*r] = true;
                }
            }
        }
        t.roots = (0..n).filter(|i| !seen[*i]).collect();
    }
    t.roots.retain(|r| *r < n);
    t
}

// ---- Protobuf ----

enum Wire<'a> {
    Varint(u64),
    Fixed64(u64),
    Len(&'a [u8]),
    Fixed32,
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn varint(&mut self) -> Option<u64> {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let byte = *self.b.get(self.i)?;
            self.i += 1;
            v |= u64::from(byte & 0x7f).checked_shl(shift)?;
            if byte & 0x80 == 0 {
                return Some(v);
            }
            shift += 7;
            if shift > 63 {
                return None;
            }
        }
    }
    fn next(&mut self) -> Option<Option<(u32, Wire<'a>)>> {
        if self.i >= self.b.len() {
            return Some(None);
        }
        let tag = self.varint()?;
        let field = (tag >> 3) as u32;
        let w = match tag & 7 {
            0 => Wire::Varint(self.varint()?),
            1 => {
                let s = self.b.get(self.i..self.i + 8)?;
                self.i += 8;
                Wire::Fixed64(u64::from_le_bytes(s.try_into().ok()?))
            }
            2 => {
                let n = self.varint()? as usize;
                let s = self.b.get(self.i..self.i.checked_add(n)?)?;
                self.i += n;
                Wire::Len(s)
            }
            5 => {
                self.i = self.i.checked_add(4).filter(|e| *e <= self.b.len())?;
                Wire::Fixed32
            }
            _ => return None,
        };
        Some(Some((field, w)))
    }
}

fn fields<'a>(b: &'a [u8]) -> Result<Vec<(u32, Wire<'a>)>> {
    let mut r = Reader { b, i: 0 };
    let mut out = vec![];
    loop {
        match r.next() {
            Some(Some(f)) => out.push(f),
            Some(None) => return Ok(out),
            None => return Err(bad("the file is damaged or is not a Spark profile.")),
        }
    }
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Doubles that arrive packed in one block or one by one.
fn doubles(out: &mut f64, w: &Wire) {
    match w {
        Wire::Len(b) => *out += (0..b.len() / 8).map(|i| f64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap())).sum::<f64>(),
        Wire::Fixed64(v) => *out += f64::from_bits(*v),
        _ => {}
    }
}

fn ints(out: &mut Vec<usize>, w: &Wire) {
    match w {
        Wire::Varint(v) => out.push(*v as usize),
        Wire::Len(b) => {
            let mut r = Reader { b, i: 0 };
            while r.i < b.len() {
                match r.varint() {
                    Some(v) => out.push(v as usize),
                    None => break,
                }
            }
        }
        _ => {}
    }
}

pub fn from_proto(b: &[u8]) -> Result<Profile> {
    let mut p = Profile { interval_us: 4000, ..Default::default() };
    let top = fields(b)?;
    if !top.iter().any(|(f, _)| *f == 2) {
        return Err(bad("it has no threads. Use a sampler (profiler) export, not a heap or health report."));
    }
    for (f, w) in top {
        match (f, w) {
            (1, Wire::Len(m)) => {
                for (mf, mw) in fields(m)? {
                    match (mf, mw) {
                        (2, Wire::Varint(v)) => p.start_ms = Some(v as i64),
                        (3, Wire::Varint(v)) if v > 0 => p.interval_us = v,
                        (11, Wire::Varint(v)) => p.end_ms = Some(v as i64),
                        _ => {}
                    }
                }
            }
            (2, Wire::Len(t)) => {
                let (mut name, mut nodes, mut roots) = (String::new(), vec![], vec![]);
                for (tf, tw) in fields(t)? {
                    match (tf, &tw) {
                        (1, Wire::Len(s)) => name = text(s),
                        (3, Wire::Len(n)) => {
                            let mut node = Node::default();
                            for (nf, nw) in fields(n)? {
                                match (nf, &nw) {
                                    (3, Wire::Len(s)) => node.class = text(s),
                                    (4, Wire::Len(s)) => node.method = text(s),
                                    (8, _) => doubles(&mut node.total, &nw),
                                    (9, _) => ints(&mut node.refs, &nw),
                                    _ => {}
                                }
                            }
                            nodes.push(node);
                        }
                        (5, _) => ints(&mut roots, &tw),
                        _ => {}
                    }
                }
                p.threads.push(finish(Thread { name, nodes, roots }));
            }
            (3, Wire::Len(e)) => {
                let (mut k, mut v) = (String::new(), String::new());
                for (ef, ew) in fields(e)? {
                    match (ef, ew) {
                        (1, Wire::Len(s)) => k = text(s),
                        (2, Wire::Len(s)) => v = text(s),
                        _ => {}
                    }
                }
                if !k.is_empty() {
                    p.class_sources.insert(k, v);
                }
            }
            _ => {}
        }
    }
    Ok(p)
}

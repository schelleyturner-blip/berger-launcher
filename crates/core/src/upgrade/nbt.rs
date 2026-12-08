//! A small reader for Minecraft's NBT files (level.dat, servers.dat). It reads only: nothing here writes NBT.
use crate::{Error, Result};
use std::{collections::HashMap, io::Read};

#[derive(Debug, Clone, PartialEq)]
pub enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Bytes(Vec<u8>),
    Str(String),
    List(Vec<Tag>),
    Compound(HashMap<String, Tag>),
    Ints(Vec<i32>),
    Longs(Vec<i64>),
}

impl Tag {
    pub fn get(&self, key: &str) -> Option<&Tag> {
        match self {
            Tag::Compound(m) => m.get(key),
            _ => None,
        }
    }
    pub fn path(&self, keys: &[&str]) -> Option<&Tag> {
        keys.iter().try_fold(self, |t, k| t.get(k))
    }
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Tag::Byte(v) => Some(*v as i64),
            Tag::Short(v) => Some(*v as i64),
            Tag::Int(v) => Some(*v as i64),
            Tag::Long(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Tag::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_list(&self) -> &[Tag] {
        match self {
            Tag::List(l) => l,
            _ => &[],
        }
    }
}

struct Cur<'a>(&'a [u8]);

impl Cur<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8]> {
        if self.0.len() < n {
            return Err(Error::Other("NBT data ended early".into()));
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i64(&mut self) -> Result<i64> {
        Ok(i64::from_be_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<String> {
        let n = self.u16()? as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
    fn len(&mut self) -> Result<usize> {
        let n = self.i32()?;
        // A bad length would otherwise ask for gigabytes.
        if n < 0 || n as usize > self.0.len() {
            return Err(Error::Other("NBT length is not valid".into()));
        }
        Ok(n as usize)
    }
    fn tag(&mut self, id: u8, depth: u32) -> Result<Tag> {
        if depth > 64 {
            return Err(Error::Other("NBT is nested too deeply".into()));
        }
        Ok(match id {
            1 => Tag::Byte(self.take(1)?[0] as i8),
            2 => Tag::Short(self.u16()? as i16),
            3 => Tag::Int(self.i32()?),
            4 => Tag::Long(self.i64()?),
            5 => Tag::Float(f32::from_bits(self.i32()? as u32)),
            6 => Tag::Double(f64::from_bits(self.i64()? as u64)),
            7 => {
                let n = self.len()?;
                Tag::Bytes(self.take(n)?.to_vec())
            }
            8 => Tag::Str(self.string()?),
            9 => {
                let inner = self.take(1)?[0];
                let n = self.len()?;
                let mut v = Vec::with_capacity(n.min(1024));
                for _ in 0..n {
                    v.push(self.tag(inner, depth + 1)?);
                }
                Tag::List(v)
            }
            10 => {
                let mut m = HashMap::new();
                loop {
                    let t = self.take(1)?[0];
                    if t == 0 {
                        break;
                    }
                    let name = self.string()?;
                    m.insert(name, self.tag(t, depth + 1)?);
                }
                Tag::Compound(m)
            }
            11 => {
                let n = self.len()?;
                Tag::Ints((0..n).map(|_| self.i32()).collect::<Result<_>>()?)
            }
            12 => {
                let n = self.len()?;
                Tag::Longs((0..n).map(|_| self.i64()).collect::<Result<_>>()?)
            }
            other => return Err(Error::Other(format!("NBT has an unknown tag type {other}"))),
        })
    }
}

/// Parse NBT bytes that are already uncompressed. The root is a named compound; its name is dropped.
pub fn parse(data: &[u8]) -> Result<Tag> {
    let mut c = Cur(data);
    let id = c.take(1)?[0];
    if id != 10 {
        return Err(Error::Other("NBT does not start with a compound".into()));
    }
    c.string()?;
    c.tag(10, 0)
}

/// Parse a file that may or may not be gzipped (level.dat is, servers.dat is not). Refuses to inflate past 64 MB.
pub fn parse_maybe_gzip(raw: &[u8]) -> Result<Tag> {
    if raw.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(raw).take(64 * 1024 * 1024).read_to_end(&mut out)?;
        parse(&out)
    } else {
        parse(raw)
    }
}

/// Test helper: write the small subset of NBT these tests need.
#[cfg(test)]
pub mod build {
    pub fn string(s: &str) -> Vec<u8> {
        let mut v = (s.len() as u16).to_be_bytes().to_vec();
        v.extend(s.as_bytes());
        v
    }
    pub fn named(id: u8, name: &str, payload: Vec<u8>) -> Vec<u8> {
        let mut v = vec![id];
        v.extend(string(name));
        v.extend(payload);
        v
    }
    pub fn int(name: &str, n: i32) -> Vec<u8> {
        named(3, name, n.to_be_bytes().to_vec())
    }
    pub fn text(name: &str, s: &str) -> Vec<u8> {
        named(8, name, string(s))
    }
    pub fn compound(name: &str, children: Vec<Vec<u8>>) -> Vec<u8> {
        let mut body: Vec<u8> = children.concat();
        body.push(0);
        named(10, name, body)
    }
    /// A list of compounds, each given as its already-built children.
    pub fn list_of_compounds(name: &str, items: Vec<Vec<Vec<u8>>>) -> Vec<u8> {
        let mut p = vec![10];
        p.extend((items.len() as i32).to_be_bytes());
        for children in items {
            p.extend(children.concat());
            p.push(0);
        }
        named(9, name, p)
    }
    pub fn gzip(data: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::build::*;
    use super::*;

    fn sample() -> Vec<u8> {
        compound("", vec![compound("Data", vec![int("DataVersion", 3955), text("LevelName", "My World"), compound("Version", vec![text("Name", "1.21.1")])])])
    }

    #[test]
    fn reads_nested_values_plain_and_gzipped() {
        for raw in [sample(), gzip(&sample())] {
            let t = parse_maybe_gzip(&raw).unwrap();
            assert_eq!(t.path(&["Data", "DataVersion"]).and_then(Tag::as_i64), Some(3955));
            assert_eq!(t.path(&["Data", "LevelName"]).and_then(Tag::as_str), Some("My World"));
            assert_eq!(t.path(&["Data", "Version", "Name"]).and_then(Tag::as_str), Some("1.21.1"));
            assert!(t.path(&["Data", "Nope"]).is_none());
        }
    }

    #[test]
    fn reads_a_server_list() {
        let raw = compound("", vec![list_of_compounds("servers", vec![vec![text("name", "Home"), text("ip", "play.example.com")], vec![text("name", "B"), text("ip", "10.0.0.2:25570")]])]);
        let t = parse(&raw).unwrap();
        let list = t.get("servers").unwrap().as_list();
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].get("ip").and_then(Tag::as_str), Some("10.0.0.2:25570"));
    }

    #[test]
    fn broken_data_is_an_error_not_a_panic() {
        let good = sample();
        assert!(parse(&good[..good.len() / 2]).is_err());
        assert!(parse(b"hello").is_err());
        assert!(parse(&[10, 0, 0, 9, 10, 0x7f, 0xff, 0xff, 0xff]).is_err());
        assert!(parse_maybe_gzip(&[0x1f, 0x8b, 1, 2, 3]).is_err());
    }
}

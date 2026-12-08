//! The three hashes Jar Audit uses, computed from one read of the file.
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha512};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hashes {
    pub sha512: String,
    pub sha1: String,
    /// CurseForge's fingerprint (MurmurHash2, seed 1, whitespace bytes left out). None for files too big to hold in memory.
    pub fingerprint: Option<u32>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hash(data: &[u8]) -> Hashes {
    let mut s512 = Sha512::new();
    let mut s1 = Sha1::new();
    // Feed both hashers in the same pass over the bytes.
    for chunk in data.chunks(1 << 20) {
        s512.update(chunk);
        s1.update(chunk);
    }
    Hashes { sha512: hex(&s512.finalize()), sha1: hex(&s1.finalize()), fingerprint: Some(fingerprint(data)) }
}

/// The same two digests for a file too big to read whole. Streams it and leaves the fingerprint out.
pub fn hash_reader(mut r: impl std::io::Read) -> std::io::Result<Hashes> {
    let (mut s512, mut s1) = (Sha512::new(), Sha1::new());
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        s512.update(&buf[..n]);
        s1.update(&buf[..n]);
    }
    Ok(Hashes { sha512: hex(&s512.finalize()), sha1: hex(&s1.finalize()), fingerprint: None })
}

const fn is_space(b: u8) -> bool {
    matches!(b, 0x09 | 0x0A | 0x0D | 0x20)
}

/// MurmurHash2 with seed 1 over the file with tab, newline, carriage return and space bytes removed.
/// The hash starts from the length, so the bytes are counted first and then hashed without making a copy.
pub fn fingerprint(data: &[u8]) -> u32 {
    const M: u32 = 0x5bd1_e995;
    let len = data.iter().filter(|b| !is_space(**b)).count() as u32;
    let mut h = 1u32 ^ len;
    let mut buf = [0u8; 4];
    let mut n = 0;
    for &b in data.iter().filter(|b| !is_space(**b)) {
        buf[n] = b;
        n += 1;
        if n == 4 {
            let mut k = u32::from_le_bytes(buf).wrapping_mul(M);
            k ^= k >> 24;
            k = k.wrapping_mul(M);
            h = h.wrapping_mul(M) ^ k;
            n = 0;
        }
    }
    if n > 0 {
        if n == 3 {
            h ^= (buf[2] as u32) << 16;
        }
        if n >= 2 {
            h ^= (buf[1] as u32) << 8;
        }
        h ^= buf[0] as u32;
        h = h.wrapping_mul(M);
    }
    h ^= h >> 13;
    h = h.wrapping_mul(M);
    h ^ (h >> 15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_digests() {
        let h = hash(b"abc");
        assert_eq!(h.sha1, "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert!(h.sha512.starts_with("ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a"));
        assert_eq!(h.sha512.len(), 128);
    }

    // Values from an independent MurmurHash2 implementation (the `murmurhash2` Python package, seed 1).
    #[test]
    fn murmur2_matches_a_reference_implementation() {
        // Spaces are dropped before hashing, so "hello world" hashes as "helloworld".
        // The reference gives 2_213_174_766 for the raw text and 2_824_650_221 for the stripped one.
        assert_eq!(fingerprint(b"helloworld"), 2_824_650_221);
        assert_eq!(fingerprint(b"hello world"), 2_824_650_221);
        assert_eq!(fingerprint(b"abcdefgh"), 1_080_400_154);
        assert_eq!(fingerprint(b"abcdefghi"), 326_929_598);
        assert_eq!(fingerprint(b"abcdefghij"), 125_300_744);
        assert_eq!(fingerprint(b"abcdefghijk"), 2_671_638_151);
        assert_eq!(fingerprint(b""), 1_540_447_798);
        assert_eq!(fingerprint(b"abcdefg"), 184_182_053);
        let all: Vec<u8> = (0..=255u8).filter(|b| !is_space(*b)).collect();
        assert_eq!(all.len(), 252);
        assert_eq!(fingerprint(&all), 2_094_645_347);
        // 0..=255 with the four space bytes removed, hashed the same either way
        let raw: Vec<u8> = (0..=255u8).collect();
        assert_eq!(fingerprint(&raw), fingerprint(&all));
    }

    #[test]
    fn streaming_matches_in_memory() {
        let data: Vec<u8> = (0..3_000_000u32).map(|i| (i * 7) as u8).collect();
        let (a, b) = (hash(&data), hash_reader(&data[..]).unwrap());
        assert_eq!((a.sha512, a.sha1), (b.sha512, b.sha1));
        assert!(b.fingerprint.is_none());
    }

    #[test]
    fn whitespace_does_not_change_the_fingerprint() {
        assert_eq!(fingerprint(b"a b\r\n\tc"), fingerprint(b"abc"));
        assert_ne!(fingerprint(b"abc"), fingerprint(b"abd"));
    }
}

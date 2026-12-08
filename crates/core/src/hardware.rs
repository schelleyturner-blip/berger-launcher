//! Looking at this computer, locally. Nothing here is sent anywhere.
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Hardware {
    pub cpu: String,
    pub cores: usize,
    pub ram_mb: u64,
    pub os: String,
}

pub fn scan() -> Hardware {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    sys.refresh_cpu_all();
    Hardware {
        cpu: sys.cpus().first().map(|c| c.brand().trim().to_owned()).unwrap_or_default(),
        cores: sys.cpus().len(),
        ram_mb: sys.total_memory() / (1024 * 1024),
        os: sysinfo::System::long_os_version().unwrap_or_else(|| std::env::consts::OS.into()),
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Tier {
    pub name: &'static str,
    pub memory_mb: u32,
    pub render_distance: u32,
    pub about: &'static str,
    /// False when this computer is likely too small for it.
    pub fits: bool,
}

/// Three pack sizes for a computer with this much RAM and this many CPU cores. Works for typed-in numbers too.
pub fn tiers(ram_mb: u64, cores: usize) -> Vec<Tier> {
    let usable = (ram_mb / 2) as u32; // leave half for Windows, the browser and Discord
    let slow = cores < 4;
    vec![
        Tier { name: "Smooth", memory_mb: usable.clamp(2048, 4096), render_distance: if slow { 8 } else { 12 }, about: "Vanilla or light mods plus performance mods. Up to about 30 mods.", fits: ram_mb >= 4096 },
        Tier { name: "Balanced", memory_mb: usable.clamp(3072, 6144), render_distance: if slow { 10 } else { 16 }, about: "A normal modded game with some shaders. Up to about 100 mods.", fits: ram_mb >= 8192 && !slow },
        Tier { name: "Heavy", memory_mb: usable.clamp(4096, 10240), render_distance: 12, about: "Big modpacks with 200 or more mods. Shaders will cost frames.", fits: ram_mb >= 16384 && cores >= 6 },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_sees_this_computer() {
        let h = scan();
        assert!(h.ram_mb > 0 && h.cores > 0);
    }

    #[test]
    fn tiers_scale_with_the_computer() {
        let small = tiers(4096, 2);
        assert_eq!(small[0].memory_mb, 2048);
        assert!(small[0].fits && !small[1].fits && !small[2].fits);
        let big = tiers(32768, 16);
        assert!(big.iter().all(|t| t.fits));
        assert_eq!((big[0].memory_mb, big[1].memory_mb, big[2].memory_mb), (4096, 6144, 10240));
    }
}

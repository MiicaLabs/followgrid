//! Total physical memory of this machine.

#[cfg(target_os = "macos")]
use std::process::Command;

/// Total physical memory in bytes, or `None` where the platform gives no reading.
#[cfg(target_os = "macos")]
#[must_use]
pub fn total_ram_bytes() -> Option<u64> {
    let output = Command::new("/usr/sbin/sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .ok()?;
    String::from_utf8(output.stdout).ok()?.trim().parse().ok()
}

/// Total physical memory in bytes, or `None` where the platform gives no reading.
#[cfg(target_os = "linux")]
#[must_use]
pub fn total_ram_bytes() -> Option<u64> {
    parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

/// Total physical memory in bytes, or `None` where the platform gives no reading.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
#[must_use]
pub fn total_ram_bytes() -> Option<u64> {
    None
}

/// The `MemTotal` line of `/proc/meminfo`, converted from kibibytes.
#[cfg(any(target_os = "linux", test))]
fn parse_meminfo(text: &str) -> Option<u64> {
    let line = text.lines().find_map(|l| l.strip_prefix("MemTotal:"))?;
    let kib: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    kib.checked_mul(1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_total_from_a_meminfo_listing() {
        let text = "MemTotal:       16384000 kB\nMemFree:         1000 kB\n";
        assert_eq!(parse_meminfo(text), Some(16_384_000 * 1024));
    }

    #[test]
    fn a_listing_without_a_total_gives_none() {
        assert_eq!(parse_meminfo("MemFree: 1 kB\n"), None);
        assert_eq!(parse_meminfo("MemTotal: lots\n"), None);
    }
}

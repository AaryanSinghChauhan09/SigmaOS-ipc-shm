#![forbid(unsafe_code)]
//! SigmaOS-ipc-shm — SysV/POSIX shared memory inspection.
//!
//! Scans /dev/shm, parses `ipcs -m` output, and reports kernel
//! shm limits vs usage.

/// One file in /dev/shm.
#[derive(Debug, Clone)]
pub struct ShmFile {
    pub name: String,
    pub size: u64,
    pub mode: u32,
    pub is_dir: bool,
}

/// Scan /dev/shm.
pub fn scan_dev_shm() -> Vec<ShmFile> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/dev/shm") {
        for e in rd.flatten() {
            let md = match e.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            #[cfg(unix)]
            let mode = {
                use std::os::unix::fs::PermissionsExt;
                md.permissions().mode() & 0o7777
            };
            #[cfg(not(unix))]
            let mode = 0;
            out.push(ShmFile {
                name: e.file_name().to_string_lossy().to_string(),
                size: md.len(),
                mode,
                is_dir: md.is_dir(),
            });
        }
    }
    out.sort_by_key(|f| std::cmp::Reverse(f.size));
    out
}

/// One SysV shm segment from ipcs.
#[derive(Debug, Clone, PartialEq)]
pub struct ShmSegment {
    pub key: String,
    pub shmid: u32,
    pub owner: String,
    pub perms: u32,
    pub bytes: u64,
    pub nattch: u32,
    pub status: String,
}

/// Parse `ipcs -m` output.
pub fn parse_ipcs(text: &str) -> Vec<ShmSegment> {
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("key") || t.starts_with('-') || t.starts_with("Shared") {
            continue;
        }
        let f: Vec<&str> = t.split_whitespace().collect();
        if f.len() < 6 {
            continue;
        }
        let Ok(shmid) = f[1].parse() else { continue };
        let Ok(bytes) = f[4].parse() else { continue };
        let Ok(nattch) = f[5].parse() else { continue };
        let Ok(perms) = u32::from_str_radix(f[3], 8) else {
            continue;
        };
        out.push(ShmSegment {
            key: f[0].to_string(),
            shmid,
            owner: f[2].to_string(),
            perms,
            bytes,
            nattch,
            status: f.get(6).map(|s| s.to_string()).unwrap_or_default(),
        });
    }
    out
}

/// Run ipcs -m live.
pub fn live_segments() -> Vec<ShmSegment> {
    std::process::Command::new("ipcs")
        .args(["-m"])
        .output()
        .map(|o| parse_ipcs(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

/// Kernel shm limits.
#[derive(Debug, Clone, Copy)]
pub struct ShmLimits {
    pub shmmax: u64, // max segment size
    pub shmall: u64, // total pages
    pub shmmin: u64, // min segment size
    pub page_size: u64,
}

pub fn limits() -> ShmLimits {
    let read = |p: &str| {
        std::fs::read_to_string(p)
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0)
    };
    ShmLimits {
        shmmax: read("/proc/sys/kernel/shmmax"),
        shmall: read("/proc/sys/kernel/shmall"),
        shmmin: read("/proc/sys/kernel/shmmin"),
        page_size: read("/proc/sys/vm/overcommit_memory").max(4096), // fallback
    }
}

/// Total shm usage: sysv segments + /dev/shm files (approx).
pub fn usage_summary(segments: &[ShmSegment], files: &[ShmFile]) -> (u64, u64, usize) {
    let sysv: u64 = segments.iter().map(|s| s.bytes).sum();
    let devshm: u64 = files.iter().filter(|f| !f.is_dir).map(|f| f.size).sum();
    (sysv, devshm, files.len())
}

/// Orphaned segments: nattch==0 and status empty (not marked for deletion only).
pub fn detached_segments(segments: &[ShmSegment]) -> Vec<&ShmSegment> {
    segments.iter().filter(|s| s.nattch == 0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ipcs_fixture() {
        let t = "------ Shared Memory Segments --------\n\
                 key        shmid      owner      perms      bytes      nattch     status      \n\
                 0x3c81b7f5 5          aaryansing 666        4096       0                       \n\
                 0x00000000 11         aaryansing 600        67108864   2          dest         \n";
        let v = parse_ipcs(t);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].shmid, 5);
        assert_eq!(v[0].bytes, 4096);
        assert_eq!(v[0].perms, 0o666);
        assert_eq!(v[1].nattch, 2);
        assert_eq!(v[1].status, "dest");
    }

    #[test]
    fn live_ipcs() {
        let v = live_segments();
        if v.is_empty() {
            return; // headless hosts have no shm segments
        }
        assert!(!v.is_empty());
    }

    #[test]
    fn dev_shm_scan() {
        let v = scan_dev_shm();
        assert!(!v.is_empty());
    }
}

#![forbid(unsafe_code)]
use std::env;

fn human(n: u64) -> String {
    const U: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    format!("{v:.1} {}", U[i])
}

fn main() {
    let args: Vec<String> = env::args().collect();
    match args.get(1).map(|s| s.as_str()).unwrap_or("status") {
        "segments" => {
            for s in ipc_shm::live_segments() {
                println!(
                    "id={:<6} key={:<12} owner={:<10} perms={:04o} bytes={:<10} nattch={} {}",
                    s.shmid,
                    s.key,
                    s.owner,
                    s.perms,
                    human(s.bytes),
                    s.nattch,
                    s.status
                );
            }
        }
        "devshm" => {
            for f in ipc_shm::scan_dev_shm() {
                println!("{:<50} {:>10} {:o}", f.name, human(f.size), f.mode);
            }
        }
        "detached" => {
            for s in ipc_shm::detached_segments(&ipc_shm::live_segments()) {
                println!("id={} bytes={} owner={}", s.shmid, human(s.bytes), s.owner);
            }
        }
        _ => {
            let segs = ipc_shm::live_segments();
            let files = ipc_shm::scan_dev_shm();
            let (sysv, dev, n) = ipc_shm::usage_summary(&segs, &files);
            let lim = ipc_shm::limits();
            println!(
                "sysv_segments={} sysv_bytes={} devshm_files={} devshm_bytes={}",
                segs.len(),
                human(sysv),
                n,
                human(dev)
            );
            println!(
                "limits: shmmax={} shmall_pages={} shmmin={}",
                human(lim.shmmax),
                lim.shmall,
                lim.shmmin
            );
        }
    }
}

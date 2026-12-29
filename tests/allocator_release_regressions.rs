//! Freed worker-thread buffers must go back to the OS instead of inflating idle RSS on glibc.
//! Kept in its own test binary because it measures whole-process memory.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::sync::{Arc, Barrier};

const WORKERS: usize = 16;
const LARGE_BUFFER: usize = 16 * 1024 * 1024;
const MEDIUM_BUFFER: usize = 10 * 1024 * 1024;
const MAX_RETAINED_BYTES: usize = 32 * 1024 * 1024;

fn anonymous_rss_bytes() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").expect("read process status");
    let kib: usize = status
        .lines()
        .find_map(|line| line.strip_prefix("RssAnon:"))
        .and_then(|value| value.trim().strip_suffix("kB"))
        .and_then(|value| value.trim().parse().ok())
        .expect("parse RssAnon");
    kib * 1024
}

fn fill_and_free(len: usize) {
    std::hint::black_box(vec![1u8; len]);
}

#[test]
fn idle_worker_threads_do_not_retain_freed_image_buffers() {
    zalo_rust::mem_compact::configure_allocator();
    let baseline = anonymous_rss_bytes();
    let freed = Arc::new(Barrier::new(WORKERS + 1));
    let measured = Arc::new(Barrier::new(WORKERS + 1));

    let workers: Vec<_> = (0..WORKERS)
        .map(|_| {
            let (freed, measured) = (freed.clone(), measured.clone());
            std::thread::spawn(move || {
                // glibc raises its dynamic thresholds after freeing the large buffer, so by
                // default the medium one lands in this thread's arena and stays resident.
                fill_and_free(LARGE_BUFFER);
                fill_and_free(MEDIUM_BUFFER);
                freed.wait();
                measured.wait();
            })
        })
        .collect();

    freed.wait();
    let retained = anonymous_rss_bytes().saturating_sub(baseline);
    measured.wait();
    for worker in workers {
        worker.join().expect("worker thread");
    }

    assert!(
        retained < MAX_RETAINED_BYTES,
        "{} MiB of freed buffers stayed resident; call mem_compact::configure_allocator() \
         before spawning threads and keep fixed glibc thresholds",
        retained / (1024 * 1024)
    );
}

//! Compares ways of reading whole files: `fs::read`, `read` and `pread` into a reused buffer,
//! and a memory map, per file size and with one or many threads.
//!
//!     cargo run --release -p tx0-sys --example read_methods -- LIST [ROUNDS] [THREADS]
//!
//! LIST is a file with one path per line, such as the output of `find DIR -type f`. The files
//! are read once to fill the page cache, then each method reads all of them ROUNDS times
//! (default 5) and touches every byte, so that a map pays for its page faults. Reported are the
//! median microseconds per file for each size class.

#[cfg(all(unix, target_pointer_width = "64"))]
mod methods {
    use std::fs::{self, File};
    use std::io::Read;
    use std::os::unix::fs::FileExt;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    use tx0_sys::map::Map;

    const CLASSES: [(u64, &str); 5] = [
        (4 << 10, "<4K"),
        (16 << 10, "4-16K"),
        (64 << 10, "16-64K"),
        (256 << 10, "64-256K"),
        (u64::MAX, ">256K"),
    ];

    #[derive(Clone, Copy)]
    enum Method {
        FsRead,
        Read,
        Pread,
        Map,
    }

    const METHODS: [(Method, &str); 4] = [
        (Method::FsRead, "fs::read"),
        (Method::Read, "read"),
        (Method::Pread, "pread"),
        (Method::Map, "mmap"),
    ];

    fn touch(bytes: &[u8]) -> u64 {
        // Sums 8-byte words so that every page is visited without making the sum the cost.
        let mut sum = 0u64;
        for chunk in bytes.chunks(4096) {
            sum = sum.wrapping_add(u64::from(chunk[0])).wrapping_add(u64::from(chunk[chunk.len() - 1]));
        }
        sum.wrapping_add(bytes.len() as u64)
    }

    fn read_one(method: Method, path: &str, buffer: &mut Vec<u8>) -> u64 {
        match method {
            Method::FsRead => touch(&fs::read(path).expect("read")),
            Method::Read => {
                let mut file = File::open(path).expect("open");
                buffer.clear();
                file.read_to_end(buffer).expect("read");
                touch(buffer)
            }
            Method::Pread => {
                let file = File::open(path).expect("open");
                let len = usize::try_from(file.metadata().expect("stat").len()).expect("size");
                buffer.resize(len, 0);
                file.read_exact_at(buffer, 0).expect("pread");
                touch(buffer)
            }
            Method::Map => {
                let file = File::open(path).expect("open");
                let len = usize::try_from(file.metadata().expect("stat").len()).expect("size");
                touch(&Map::new(&file, len as u64).expect("mmap"))
            }
        }
    }

    /// Reads all `files` with `threads` threads and returns the seconds taken.
    fn run(method: Method, files: &[String], threads: usize) -> f64 {
        let next = AtomicUsize::new(0);
        let start = Instant::now();
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    let mut buffer = Vec::new();
                    let mut sum = 0u64;
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(path) = files.get(i) else { break };
                        sum = sum.wrapping_add(read_one(method, path, &mut buffer));
                    }
                    std::hint::black_box(sum);
                });
            }
        });
        start.elapsed().as_secs_f64()
    }

    pub(crate) fn main() {
        let args: Vec<String> = std::env::args().collect();
        let list = args.get(1).expect("usage: read_methods LIST [ROUNDS] [THREADS]");
        let rounds: usize = args.get(2).map_or(5, |r| r.parse().expect("ROUNDS"));
        let threads: usize = args.get(3).map_or(1, |t| t.parse().expect("THREADS"));
        let mut classes: Vec<Vec<String>> = vec![Vec::new(); CLASSES.len()];
        for path in fs::read_to_string(list).expect("list").lines() {
            let Ok(meta) = fs::metadata(path) else { continue };
            if !meta.is_file() || meta.len() == 0 {
                continue;
            }
            let class = CLASSES.iter().position(|(limit, _)| meta.len() < *limit).expect("a class");
            classes[class].push(path.to_owned());
        }
        println!("{threads} thread(s), median of {rounds} rounds, microseconds per file");
        print!("{:<9} {:>7}", "size", "files");
        for (_, name) in METHODS {
            print!(" {name:>9}");
        }
        println!();
        for (files, (_, label)) in classes.iter().zip(CLASSES) {
            if files.is_empty() {
                continue;
            }
            run(Method::Read, files, threads);
            print!("{label:<9} {:>7}", files.len());
            for (method, _) in METHODS {
                let mut times: Vec<f64> = (0..rounds).map(|_| run(method, files, threads)).collect();
                times.sort_by(f64::total_cmp);
                #[allow(clippy::cast_precision_loss)]
                let per_file = times[times.len() / 2] / files.len() as f64 * 1e6;
                print!(" {per_file:>9.2}");
            }
            println!();
        }
    }
}

fn main() {
    #[cfg(all(unix, target_pointer_width = "64"))]
    methods::main();
}

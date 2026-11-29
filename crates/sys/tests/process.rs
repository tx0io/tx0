//! Forking, redirecting and waiting on descriptors. These exist for the daemon, which runs
//! on Linux only; elsewhere every call must refuse cleanly instead of pretending to work.

use std::time::Duration;

use tx0_sys::process;

#[cfg(target_os = "linux")]
mod linux {
    use std::io::{Read, Write};
    use std::os::fd::AsRawFd;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use tx0_sys::process;

    #[test]
    fn a_process_with_threads_is_not_forked() {
        let (stop, wait) = mpsc::channel::<()>();
        let helper = std::thread::spawn(move || wait.recv());
        let error = process::fork().unwrap_err();
        assert!(error.to_string().contains("more than one thread"), "{error}");
        stop.send(()).unwrap();
        helper.join().unwrap().unwrap();
    }

    #[test]
    fn a_redirected_descriptor_writes_where_the_other_one_does() {
        let (mut first_read, first_write) = std::io::pipe().unwrap();
        let (mut second_read, mut second_write) = std::io::pipe().unwrap();
        process::redirect(first_write.as_raw_fd(), second_write.as_raw_fd()).unwrap();
        second_write.write_all(b"moved").unwrap();
        drop(second_write);
        drop(first_write);
        let mut got = String::new();
        first_read.read_to_string(&mut got).unwrap();
        assert_eq!(got, "moved");
        // The second pipe lost its only writer when the descriptor was replaced.
        let mut rest = Vec::new();
        assert_eq!(second_read.read_to_end(&mut rest).unwrap(), 0);
    }

    #[test]
    fn redirecting_a_descriptor_that_is_not_open_fails() {
        let error = process::redirect(-1, 1000).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(9), "EBADF: {error}");
    }

    #[test]
    fn waiting_reports_which_descriptors_can_be_read() {
        let (quiet_read, quiet_write) = std::io::pipe().unwrap();
        let (busy_read, mut busy_write) = std::io::pipe().unwrap();
        let fds = [quiet_read.as_raw_fd(), busy_read.as_raw_fd()];

        let start = Instant::now();
        assert_eq!(process::wait_readable(&fds, Some(Duration::from_millis(100))).unwrap(), [false, false]);
        assert!(start.elapsed() >= Duration::from_millis(80), "the timeout is kept");

        busy_write.write_all(b"x").unwrap();
        assert_eq!(process::wait_readable(&fds, None).unwrap(), [false, true]);

        // A closed other side counts as readable: reading reports the end.
        drop(busy_write);
        drop(quiet_write);
        assert_eq!(process::wait_readable(&fds, Some(Duration::ZERO)).unwrap(), [true, true]);
    }

    #[test]
    fn trimming_memory_keeps_what_is_held() {
        let held: Vec<u64> = (0..100_000).collect();
        drop((0..100_000u32).map(|i| vec![i.to_le_bytes()[0]; 64]).collect::<Vec<_>>());
        process::trim_memory();
        assert_eq!(held.iter().sum::<u64>(), 99_999 * 100_000 / 2);
    }
}

/// Without fork the daemon is off; each call says so instead of doing something else.
#[cfg(not(target_os = "linux"))]
#[test]
fn every_call_refuses_where_there_is_no_fork() {
    use std::io::ErrorKind;
    assert_eq!(process::fork().unwrap_err().kind(), ErrorKind::Unsupported);
    assert_eq!(process::redirect(1, 2).unwrap_err().kind(), ErrorKind::Unsupported);
    assert_eq!(process::new_session().unwrap_err().kind(), ErrorKind::Unsupported);
    assert_eq!(
        process::wait_readable(&[0], Some(Duration::ZERO)).unwrap_err().kind(),
        ErrorKind::Unsupported
    );
    assert_eq!(process::reap(), 0);
    assert!(process::reap_each().is_empty());
    process::trim_memory();
}

/// The waiting of a terminal or watcher must not spin: an empty wait with a timeout takes
/// about that long, on every system where it is offered.
#[cfg(target_os = "linux")]
#[test]
fn an_empty_wait_sleeps_for_its_timeout() {
    let start = std::time::Instant::now();
    assert_eq!(process::wait_readable(&[], Some(Duration::from_millis(60))).unwrap(), Vec::<bool>::new());
    assert!(start.elapsed() >= Duration::from_millis(50));
}

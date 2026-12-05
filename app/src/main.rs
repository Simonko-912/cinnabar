#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod entry;

#[cfg(all(feature = "mimalloc", not(feature = "alloc-stats")))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(all(feature = "alloc-stats", feature = "mimalloc"))]
#[global_allocator]
static ALLOCATOR: test_alloc::TrackingAllocator<mimalloc::MiMalloc> =
    test_alloc::TrackingAllocator(mimalloc::MiMalloc);

#[cfg(all(feature = "alloc-stats", not(feature = "mimalloc")))]
#[global_allocator]
static ALLOCATOR: test_alloc::TrackingAllocator<std::alloc::System> =
    test_alloc::TrackingAllocator(std::alloc::System);

/// Appends one line to the card-side boot log right away, so a start that dies early
/// still shows how far the process got before the OS killed it. Horizon writes beside
/// the NRO; other targets keep their normal logging and this stays quiet.
fn boot_note(msg: &str) {
    #[cfg(target_os = "horizon")]
    {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("sdmc:/switch/cinnabar/log.txt")
        {
            let _ = writeln!(file, "{msg}");
            let _ = file.flush();
        }
    }
    #[cfg(not(target_os = "horizon"))]
    {
        let _ = msg;
    }
}

/// Runs the client through its shared startup and exit dispatch.
fn main() {
    boot_note(&format!(
        "boot: argv={}",
        std::env::args_os().count()
    ));
    std::panic::set_hook(Box::new(|info| boot_note(&format!("panic: {info}"))));
    cinnabar::lifecycle::record_launch();
    boot_note("boot: launch recorded");
    entry::dispatch();
    boot_note("boot: dispatch returned");
}

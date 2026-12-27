mod config;
mod overlay;
mod platform;
mod render;
mod stats;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use config::Config;
use platform::{NativeSurface, PlatformEvent};
use render::Renderer;
use stats::StatsCollector;

static SHOULD_EXIT: AtomicBool = AtomicBool::new(false);

fn install_signal_handlers() {
    #[cfg(target_os = "linux")]
    unsafe {
        extern "C" fn handle_sig(_: libc::c_int) {
            SHOULD_EXIT.store(true, Ordering::Release);
        }
        libc::signal(libc::SIGINT, handle_sig as *const () as libc::sighandler_t);
        libc::signal(libc::SIGTERM, handle_sig as *const () as libc::sighandler_t);
    }
}

fn main() {
    if let Err(err) = run() {
        eprintln!("litewall error: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    install_signal_handlers();
    let cfg = Config::load()?;

    // Headless snapshot mode for quick verification / preset thumbnails.
    if let Some(ref out_path) = cfg.snapshot_path {
        let mut renderer = Renderer::new_headless(&cfg, cfg.width, cfg.height)?;
        let mut stats = StatsCollector::new(cfg.target_fps);
        stats.force_fps(cfg.target_fps as f32);
        renderer.render_snapshot(&cfg, stats.snapshot(), cfg.snapshot_time, out_path)?;
        eprintln!(
            "litewall: saved {}x{} snapshot ({}) to {}",
            cfg.width,
            cfg.height,
            cfg.preset.as_str(),
            out_path.display()
        );
        return Ok(());
    }

    let mut surface = NativeSurface::open(&cfg)?;
    let (width, height) = surface.size();
    let (raw_display, raw_window) = surface.raw_handles();

    eprintln!(
        "litewall: running on {} ({}x{}, preset={}, fps={}, particles={}, overlay={})",
        surface.backend_name(),
        width,
        height,
        cfg.preset.as_str(),
        cfg.target_fps,
        cfg.particles,
        if cfg.show_overlay {
            cfg.overlay_position.as_str()
        } else {
            "off"
        }
    );

    let mut renderer = Renderer::new_with_surface(&cfg, width, height, raw_display, raw_window)?;
    let mut stats = StatsCollector::new(cfg.target_fps);
    renderer.update_overlay(&cfg, stats.snapshot());

    let frame_budget = Duration::from_secs_f64(1.0 / cfg.target_fps as f64);
    let mut prev = Instant::now();
    let mut sim_time = 0.0f32;

    while !SHOULD_EXIT.load(Ordering::Acquire) {
        let frame_start = Instant::now();
        let dt = frame_start.duration_since(prev).as_secs_f32().clamp(0.0, 0.25);
        prev = frame_start;
        sim_time += dt * cfg.speed;

        for ev in surface.poll_events() {
            match ev {
                PlatformEvent::Resize(w, h) => {
                    renderer.resize(w, h);
                    renderer.update_overlay(&cfg, stats.snapshot());
                }
                PlatformEvent::Close => {
                    SHOULD_EXIT.store(true, Ordering::Release);
                }
            }
        }

        if SHOULD_EXIT.load(Ordering::Acquire) {
            break;
        }

        if stats.tick_frame() {
            renderer.update_overlay(&cfg, stats.snapshot());
        }

        renderer.render_frame(&cfg, dt * cfg.speed, sim_time)?;

        let elapsed = frame_start.elapsed();
        if elapsed < frame_budget {
            std::thread::sleep(frame_budget - elapsed);
        }
    }

    Ok(())
}

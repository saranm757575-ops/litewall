use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub struct StatsSnapshot {
    pub fps: f32,
    pub ram_used_gib: f32,
    pub ram_total_gib: f32,
    pub ram_percent: u8,
    pub temp_celsius: Option<f32>,
}

impl Default for StatsSnapshot {
    fn default() -> Self {
        Self {
            fps: 0.0,
            ram_used_gib: 0.0,
            ram_total_gib: 0.0,
            ram_percent: 0,
            temp_celsius: None,
        }
    }
}

/// Zero-allocation steady-state system stats collector.
/// Polls OS memory and thermal sensors at 1 Hz to keep CPU overhead near 0%.
pub struct StatsCollector {
    last_frame: Instant,
    last_poll: Instant,
    poll_interval: Duration,
    ema_fps: f32,
    frame_count: u32,
    snapshot: StatsSnapshot,
    #[cfg(target_os = "linux")]
    linux_sensor: LinuxSensor,
}

impl StatsCollector {
    pub fn new(initial_fps_hint: u32) -> Self {
        let now = Instant::now();
        let mut collector = Self {
            last_frame: now,
            last_poll: now - Duration::from_secs(2),
            poll_interval: Duration::from_secs(1),
            ema_fps: initial_fps_hint as f32,
            frame_count: 0,
            snapshot: StatsSnapshot::default(),
            #[cfg(target_os = "linux")]
            linux_sensor: LinuxSensor::discover(),
        };
        collector.poll_system_metrics(now);
        collector
    }

    /// Record a rendered frame and return `true` if the displayed snapshot changed.
    pub fn tick_frame(&mut self) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;
        if dt > 1e-4 && dt < 5.0 {
            let inst_fps = 1.0 / dt;
            // Smooth exponential moving average so readout feels calm and readable.
            self.ema_fps = self.ema_fps * 0.90 + inst_fps * 0.10;
        }
        self.frame_count += 1;

        if now.duration_since(self.last_poll) >= self.poll_interval {
            self.poll_system_metrics(now);
            return true;
        }
        false
    }

    pub fn snapshot(&self) -> StatsSnapshot {
        self.snapshot
    }

    pub fn force_fps(&mut self, fps: f32) {
        self.ema_fps = fps;
        self.snapshot.fps = fps;
    }

    fn poll_system_metrics(&mut self, now: Instant) {
        let elapsed = now.duration_since(self.last_poll).as_secs_f32().max(0.001);
        if self.frame_count > 0 {
            let avg_fps = self.frame_count as f32 / elapsed;
            self.snapshot.fps = self.ema_fps * 0.5 + avg_fps * 0.5;
        } else {
            self.snapshot.fps = self.ema_fps;
        }
        self.frame_count = 0;
        self.last_poll = now;

        #[cfg(target_os = "linux")]
        {
            let (used, total, pct) = read_linux_memory();
            self.snapshot.ram_used_gib = used;
            self.snapshot.ram_total_gib = total;
            self.snapshot.ram_percent = pct;
            self.snapshot.temp_celsius = self.linux_sensor.read_celsius();
        }

        #[cfg(target_os = "windows")]
        {
            let (used, total, pct) = read_windows_memory();
            self.snapshot.ram_used_gib = used;
            self.snapshot.ram_total_gib = total;
            self.snapshot.ram_percent = pct;
            // Windows does not expose unprivileged CPU die temperature via Win32 directly.
            // Returns None cleanly so the overlay shows `--` unless a sensor provider is attached.
            self.snapshot.temp_celsius = read_windows_temp_stub();
        }

        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            self.snapshot.ram_used_gib = 0.0;
            self.snapshot.ram_total_gib = 0.0;
            self.snapshot.ram_percent = 0;
            self.snapshot.temp_celsius = None;
        }
    }
}

#[cfg(target_os = "linux")]
struct LinuxSensor {
    path: Option<std::path::PathBuf>,
    buf: [u8; 64],
}

#[cfg(target_os = "linux")]
impl LinuxSensor {
    fn discover() -> Self {
        Self {
            path: find_best_linux_temp_path(),
            buf: [0u8; 64],
        }
    }

    fn read_celsius(&mut self) -> Option<f32> {
        use std::io::Read;
        let path = self.path.as_ref()?;
        let mut file = std::fs::File::open(path).ok()?;
        let n = file.read(&mut self.buf).ok()?;
        let text = std::str::from_utf8(&self.buf[..n]).ok()?;
        parse_millidegrees(text)
    }
}

#[cfg(target_os = "linux")]
fn find_best_linux_temp_path() -> Option<std::path::PathBuf> {
    use std::fs;
    use std::path::Path;

    let preferred_hwmon = ["coretemp", "k10temp", "zenpower", "cpu_thermal", "amdgpu", "acpitz"];
    let mut best_hwmon: Option<(usize, std::path::PathBuf)> = None;

    if let Ok(entries) = fs::read_dir(Path::new("/sys/class/hwmon")) {
        for entry in entries.flatten() {
            let dir = entry.path();
            let name = fs::read_to_string(dir.join("name"))
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            let priority = preferred_hwmon
                .iter()
                .position(|p| name.contains(p))
                .unwrap_or(preferred_hwmon.len());
            let temp_file = dir.join("temp1_input");
            if temp_file.is_file() {
                if let Ok(raw) = fs::read_to_string(&temp_file) {
                    if parse_millidegrees(&raw).is_some() {
                        match &best_hwmon {
                            Some((best_prio, _)) if *best_prio <= priority => {}
                            _ => best_hwmon = Some((priority, temp_file)),
                        }
                    }
                }
            }
        }
    }

    if let Some((_, path)) = best_hwmon {
        return Some(path);
    }

    // Fallback to /sys/class/thermal/thermal_zone*/temp
    let mut fallback: Option<std::path::PathBuf> = None;
    if let Ok(entries) = fs::read_dir(Path::new("/sys/class/thermal")) {
        for entry in entries.flatten() {
            let dir = entry.path();
            let name = dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if !name.starts_with("thermal_zone") {
                continue;
            }
            let zone_type = fs::read_to_string(dir.join("type"))
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            let temp_file = dir.join("temp");
            if !temp_file.is_file() {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&temp_file) else {
                continue;
            };
            if parse_millidegrees(&raw).is_none() {
                continue;
            }
            if zone_type.contains("x86_pkg") || zone_type.contains("cpu") || zone_type.contains("soc") {
                return Some(temp_file);
            }
            if fallback.is_none() {
                fallback = Some(temp_file);
            }
        }
    }
    fallback
}

#[cfg(target_os = "linux")]
fn read_linux_memory() -> (f32, f32, u8) {
    use std::io::Read;
    let mut buf = [0u8; 2048];
    let Ok(mut file) = std::fs::File::open("/proc/meminfo") else {
        return (0.0, 0.0, 0);
    };
    let Ok(n) = file.read(&mut buf) else {
        return (0.0, 0.0, 0);
    };
    let Ok(text) = std::str::from_utf8(&buf[..n]) else {
        return (0.0, 0.0, 0);
    };
    parse_proc_meminfo(text)
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn parse_proc_meminfo(text: &str) -> (f32, f32, u8) {
    let mut mem_total_kib: u64 = 0;
    let mut mem_available_kib: u64 = 0;
    let mut mem_free_kib: u64 = 0;
    let mut has_available = false;

    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            mem_total_kib = parse_kib_field(rest);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            mem_available_kib = parse_kib_field(rest);
            has_available = true;
        } else if let Some(rest) = line.strip_prefix("MemFree:") {
            mem_free_kib = parse_kib_field(rest);
        }
    }

    if mem_total_kib == 0 {
        return (0.0, 0.0, 0);
    }
    let avail = if has_available {
        mem_available_kib
    } else {
        mem_free_kib
    };
    let used_kib = mem_total_kib.saturating_sub(avail);
    let total_gib = mem_total_kib as f32 / (1024.0 * 1024.0);
    let used_gib = used_kib as f32 / (1024.0 * 1024.0);
    let pct = ((used_kib as f64 / mem_total_kib as f64) * 100.0)
        .round()
        .clamp(0.0, 100.0) as u8;
    (used_gib, total_gib, pct)
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_kib_field(s: &str) -> u64 {
    s.split_whitespace()
        .next()
        .and_then(|num| num.parse::<u64>().ok())
        .unwrap_or(0)
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn parse_millidegrees(s: &str) -> Option<f32> {
    let raw = s.trim().parse::<f32>().ok()?;
    let c = if raw > 200.0 { raw / 1000.0 } else { raw };
    if (0.0..=130.0).contains(&c) {
        Some(c)
    } else {
        None
    }
}

#[cfg(target_os = "windows")]
fn read_windows_memory() -> (f32, f32, u8) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut status) == 0 || status.ullTotalPhys == 0 {
            return (0.0, 0.0, 0);
        }
        let total = status.ullTotalPhys as f64;
        let avail = status.ullAvailPhys as f64;
        let used = (total - avail).max(0.0);
        let div = 1024.0 * 1024.0 * 1024.0;
        let pct = status.dwMemoryLoad.min(100) as u8;
        ((used / div) as f32, (total / div) as f32, pct)
    }
}

#[cfg(target_os = "windows")]
fn read_windows_temp_stub() -> Option<f32> {
    // Optional future hook: LibreHardwareMonitor / PawnIO shared memory or ACPI thermal zone.
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_meminfo_accurately() {
        let sample = "\
MemTotal:       16384000 kB
MemFree:         2048000 kB
MemAvailable:   12288000 kB
Buffers:          512000 kB
";
        let (used, total, pct) = parse_proc_meminfo(sample);
        assert!((total - 15.625).abs() < 0.01);
        assert!((used - 3.90625).abs() < 0.01);
        assert_eq!(pct, 25);
    }

    #[test]
    fn parses_millidegrees_and_rejects_bogus() {
        assert_eq!(parse_millidegrees("48250\n"), Some(48.25));
        assert_eq!(parse_millidegrees("52"), Some(52.0));
        assert_eq!(parse_millidegrees("-15000"), None);
        assert_eq!(parse_millidegrees("250000"), None);
    }
}

use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderPreset {
    Aurora,
    Nebula,
    Dusk,
}

impl ShaderPreset {
    pub fn id(self) -> u32 {
        match self {
            Self::Aurora => 0,
            Self::Nebula => 1,
            Self::Dusk => 2,
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "aurora" => Some(Self::Aurora),
            "nebula" => Some(Self::Nebula),
            "dusk" | "horizon" => Some(Self::Dusk),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Aurora => "aurora",
            Self::Nebula => "nebula",
            Self::Dusk => "dusk",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayPosition {
    TopLeft,
    CenterLeft,
    BottomLeft,
}

impl OverlayPosition {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "top-left" | "topleft" | "top" => Some(Self::TopLeft),
            "center-left" | "centerleft" | "middle-left" | "center" | "middle" => {
                Some(Self::CenterLeft)
            }
            "bottom-left" | "bottomleft" | "bottom" => Some(Self::BottomLeft),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::TopLeft => "top-left",
            Self::CenterLeft => "center-left",
            Self::BottomLeft => "bottom-left",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    Auto,
    Wayland,
    X11,
    WorkerW,
    Window,
}

impl BackendKind {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "wayland" | "wlr" => Some(Self::Wayland),
            "x11" | "xcb" => Some(Self::X11),
            "workerw" | "windows" | "win32" => Some(Self::WorkerW),
            "window" | "preview" => Some(Self::Window),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub preset: ShaderPreset,
    pub target_fps: u32,
    pub particles: usize,
    pub show_overlay: bool,
    pub overlay_position: OverlayPosition,
    pub overlay_margin_x: f32,
    pub overlay_margin_y: f32,
    pub overlay_scale: f32,
    pub font_path: Option<PathBuf>,
    pub backend: BackendKind,
    pub width: u32,
    pub height: u32,
    pub speed: f32,
    pub snapshot_path: Option<PathBuf>,
    pub snapshot_time: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            preset: ShaderPreset::Aurora,
            target_fps: 30,
            particles: 48,
            show_overlay: true,
            overlay_position: OverlayPosition::CenterLeft,
            overlay_margin_x: 36.0,
            overlay_margin_y: 36.0,
            overlay_scale: 1.0,
            font_path: None,
            backend: BackendKind::Auto,
            width: 1280,
            height: 720,
            speed: 1.0,
            snapshot_path: None,
            snapshot_time: 12.5,
        }
    }
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let mut cfg = Self::default();

        if let Some(path) = default_config_path() {
            if let Ok(contents) = fs::read_to_string(&path) {
                cfg.apply_kv(&contents);
            }
        }

        let args: Vec<String> = env::args().collect();
        cfg.apply_args(&args[1..])?;
        Ok(cfg)
    }

    pub fn apply_kv(&mut self, text: &str) {
        for raw_line in text.lines() {
            let line = raw_line.split('#').next().unwrap_or("").trim();
            if line.is_empty() || line.starts_with('[') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().trim_matches('"').trim_matches('\'');

            match key.as_str() {
                "preset" | "shader" => {
                    if let Some(p) = ShaderPreset::from_str(val) {
                        self.preset = p;
                    }
                }
                "fps" | "target_fps" => {
                    if let Ok(n) = val.parse::<u32>() {
                        self.target_fps = n.clamp(1, 240);
                    }
                }
                "particles" => {
                    if let Ok(n) = val.parse::<usize>() {
                        self.particles = n.min(256);
                    }
                }
                "overlay" | "show_overlay" => match val.to_ascii_lowercase().as_str() {
                    "true" | "1" | "yes" | "on" => self.show_overlay = true,
                    "false" | "0" | "no" | "off" => self.show_overlay = false,
                    _ => {}
                },
                "overlay_position" | "position" => {
                    if let Some(pos) = OverlayPosition::from_str(val) {
                        self.overlay_position = pos;
                    }
                }
                "overlay_margin_x" | "margin_x" => {
                    if let Ok(m) = val.parse::<f32>() {
                        self.overlay_margin_x = m.clamp(0.0, 400.0);
                    }
                }
                "overlay_margin_y" | "margin_y" => {
                    if let Ok(m) = val.parse::<f32>() {
                        self.overlay_margin_y = m.clamp(0.0, 400.0);
                    }
                }
                "overlay_scale" | "scale" => {
                    if let Ok(s) = val.parse::<f32>() {
                        self.overlay_scale = s.clamp(0.5, 3.0);
                    }
                }
                "font" | "font_path" => {
                    if !val.is_empty() {
                        self.font_path = Some(PathBuf::from(val));
                    }
                }
                "backend" => {
                    if let Some(b) = BackendKind::from_str(val) {
                        self.backend = b;
                    }
                }
                "speed" => {
                    if let Ok(s) = val.parse::<f32>() {
                        self.speed = s.clamp(0.0, 5.0);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn apply_args(&mut self, args: &[String]) -> Result<(), String> {
        let mut i = 0;
        while i < args.len() {
            let arg = args[i].as_str();
            let next = |idx: &mut usize| -> Result<String, String> {
                *idx += 1;
                args.get(*idx)
                    .cloned()
                    .ok_or_else(|| format!("missing value for {arg}"))
            };

            match arg {
                "-h" | "--help" => {
                    print_help();
                    std::process::exit(0);
                }
                "-V" | "--version" => {
                    println!("litewall {}", env!("CARGO_PKG_VERSION"));
                    std::process::exit(0);
                }
                "--preset" | "-p" => {
                    let v = next(&mut i)?;
                    self.preset = ShaderPreset::from_str(&v)
                        .ok_or_else(|| format!("unknown preset '{v}' (expected: aurora, nebula, dusk)"))?;
                }
                "--fps" => {
                    let v = next(&mut i)?;
                    self.target_fps = v
                        .parse::<u32>()
                        .map_err(|_| format!("invalid fps '{v}'"))?
                        .clamp(1, 240);
                }
                "--particles" => {
                    let v = next(&mut i)?;
                    self.particles = v
                        .parse::<usize>()
                        .map_err(|_| format!("invalid particle count '{v}'"))?
                        .min(256);
                }
                "--no-overlay" => {
                    self.show_overlay = false;
                }
                "--overlay-pos" => {
                    let v = next(&mut i)?;
                    self.overlay_position = OverlayPosition::from_str(&v).ok_or_else(|| {
                        format!("unknown overlay position '{v}' (expected: top-left, center-left, bottom-left)")
                    })?;
                }
                "--overlay-scale" => {
                    let v = next(&mut i)?;
                    self.overlay_scale = v
                        .parse::<f32>()
                        .map_err(|_| format!("invalid overlay scale '{v}'"))?
                        .clamp(0.5, 3.0);
                }
                "--font" => {
                    let v = next(&mut i)?;
                    self.font_path = Some(PathBuf::from(v));
                }
                "--backend" => {
                    let v = next(&mut i)?;
                    self.backend = BackendKind::from_str(&v).ok_or_else(|| {
                        format!("unknown backend '{v}' (expected: auto, wayland, x11, workerw, window)")
                    })?;
                }
                "--preview" => {
                    self.backend = BackendKind::Window;
                }
                "--size" => {
                    let v = next(&mut i)?;
                    let (w, h) = v
                        .split_once('x')
                        .or_else(|| v.split_once('X'))
                        .ok_or_else(|| format!("invalid size '{v}' (expected WxH, e.g. 1280x720)"))?;
                    self.width = w
                        .parse::<u32>()
                        .map_err(|_| format!("invalid width '{w}'"))?
                        .clamp(320, 7680);
                    self.height = h
                        .parse::<u32>()
                        .map_err(|_| format!("invalid height '{h}'"))?
                        .clamp(240, 4320);
                }
                "--speed" => {
                    let v = next(&mut i)?;
                    self.speed = v
                        .parse::<f32>()
                        .map_err(|_| format!("invalid speed '{v}'"))?
                        .clamp(0.0, 5.0);
                }
                "--config" => {
                    let v = next(&mut i)?;
                    let text = fs::read_to_string(&v)
                        .map_err(|e| format!("failed to read config '{v}': {e}"))?;
                    self.apply_kv(&text);
                }
                "--snapshot" => {
                    let v = next(&mut i)?;
                    self.snapshot_path = Some(PathBuf::from(v));
                }
                "--snapshot-time" => {
                    let v = next(&mut i)?;
                    self.snapshot_time = v
                        .parse::<f32>()
                        .map_err(|_| format!("invalid snapshot time '{v}'"))?;
                }
                other => {
                    return Err(format!("unknown argument '{other}' (try --help)"));
                }
            }
            i += 1;
        }
        Ok(())
    }
}

pub fn default_config_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("litewall").join("config.toml"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(xdg) = env::var_os("XDG_CONFIG_HOME") {
            Some(PathBuf::from(xdg).join("litewall").join("config.toml"))
        } else {
            env::var_os("HOME").map(|home| {
                PathBuf::from(home)
                    .join(".config")
                    .join("litewall")
                    .join("config.toml")
            })
        }
    }
}

fn print_help() {
    println!(
        "\
litewall {} — ultra-lightweight GPU wallpaper engine

USAGE:
    litewall [OPTIONS]

OPTIONS:
    -p, --preset <NAME>       Shader preset: aurora, nebula, dusk (default: aurora)
        --fps <N>             Target frame rate, 1..240 (default: 30)
        --particles <N>       Minimal floating particle count, 0..256 (default: 48)
        --speed <F>           Animation speed multiplier (default: 1.0)
        --overlay-pos <POS>   top-left, center-left, bottom-left (default: center-left)
        --overlay-scale <F>   Text overlay scale, 0.5..3.0 (default: 1.0)
        --no-overlay          Disable the floating left-side stats text
        --font <PATH>         Custom .ttf/.otf font path for overlay text
        --backend <NAME>      auto, wayland, x11, workerw, window (default: auto)
        --preview             Open as a normal preview window
        --size <WxH>          Preview / snapshot size (default: 1280x720)
        --config <PATH>       Load key=value / TOML-lite config file
        --snapshot <PATH>     Render one frame offscreen to a PNG and exit
        --snapshot-time <SEC> Simulation time for --snapshot (default: 12.5)
    -V, --version             Print version
    -h, --help                Print help",
        env!("CARGO_PKG_VERSION")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kv_config() {
        let mut cfg = Config::default();
        cfg.apply_kv(
            "
            # comment
            [wallpaper]
            preset = \"nebula\"
            fps = 45
            particles = 80
            overlay_position = bottom-left
            overlay_scale = 1.25
            speed = 0.7
            show_overlay = true
            ",
        );
        assert_eq!(cfg.preset, ShaderPreset::Nebula);
        assert_eq!(cfg.target_fps, 45);
        assert_eq!(cfg.particles, 80);
        assert_eq!(cfg.overlay_position, OverlayPosition::BottomLeft);
        assert!((cfg.overlay_scale - 1.25).abs() < 1e-4);
        assert!((cfg.speed - 0.7).abs() < 1e-4);
        assert!(cfg.show_overlay);
    }

    #[test]
    fn parses_cli_flags_and_clamps() {
        let mut cfg = Config::default();
        let args: Vec<String> = [
            "--preset",
            "dusk",
            "--fps",
            "500",
            "--particles",
            "999",
            "--overlay-pos",
            "top-left",
            "--size",
            "1920x1080",
            "--preview",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        cfg.apply_args(&args).unwrap();
        assert_eq!(cfg.preset, ShaderPreset::Dusk);
        assert_eq!(cfg.target_fps, 240);
        assert_eq!(cfg.particles, 256);
        assert_eq!(cfg.overlay_position, OverlayPosition::TopLeft);
        assert_eq!(cfg.backend, BackendKind::Window);
        assert_eq!((cfg.width, cfg.height), (1920, 1080));
    }

    #[test]
    fn rejects_invalid_preset() {
        let mut cfg = Config::default();
        let args = vec!["--preset".to_string(), "invalid".to_string()];
        assert!(cfg.apply_args(&args).is_err());
    }
}

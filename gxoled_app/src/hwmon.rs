//! Sensor readings for the System Monitor widget (v0.8.0).
//!
//! GxOled measures what Windows tells every program without special rights: CPU load (`GetSystemTimes`), memory
//! (`GlobalMemoryStatusEx`) and GPU load (the "GPU Engine" performance counters, any vendor), plus the NVIDIA
//! driver's own library for GPU temperature and load (`nvml.dll`) and the AMD driver's for a Radeon's temperature
//! (`atiadlxx.dll`), both loaded from System32 only. Everything else —
//! CPU temperature above all, and the frame rate — needs a sensor app that already runs with the necessary rights
//! and publishes its readings for other programs:
//!
//! - **HWiNFO**: the shared memory `Global\HWiNFO_SENS_SM2` (enable "Shared Memory Support" in its settings);
//! - **AIDA64**: the shared memory `AIDA64_SensorValues` (Preferences → External Applications);
//! - **LibreHardwareMonitor / OpenHardwareMonitor**: the JSON of their built-in web server,
//!   `http://127.0.0.1:8085/data.json` (Options → Remote Web Server → Run). GxOled only ever connects to this PC;
//! - **RivaTuner Statistics Server**: the shared memory `RTSSSharedMemoryV2` (frame rate of the game in front);
//! - **MSI Afterburner** (v0.9.0): the shared memory `MAHMSharedMemory` of its hardware monitor — CPU and GPU
//!   temperature and load, frame rate. Read together with RTSS (the same switch); Afterburner usually starts RTSS;
//! - **Core Temp** (v0.9.0): the shared memory `CoreTempMappingObjectEx` (CPU temperature of every core).
//!
//! CPUID HWMonitor has no interface other programs can read; it is therefore not supported. Values nobody
//! provides stay `None` and the OLED shows `--`.
//!
//! The parsers below work on plain bytes and are tested on every platform; only the reading of the shared
//! memory, the performance counters and the libraries is Windows code.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use gxoled_draw::monitor::HwStats;

/// What one sensor app reported. Every value is optional.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Readings {
    pub cpu_load: Option<f32>,
    pub cpu_temp: Option<f32>,
    pub gpu_load: Option<f32>,
    pub gpu_temp: Option<f32>,
    pub ram_used_gb: Option<f32>,
    pub ram_load: Option<f32>,
    pub fps: Option<f32>,
}

impl Readings {
    /// Fill the gaps of `self` from `other` (earlier sources win).
    fn or(mut self, other: &Readings) -> Readings {
        self.cpu_load = self.cpu_load.or(other.cpu_load);
        self.cpu_temp = self.cpu_temp.or(other.cpu_temp);
        self.gpu_load = self.gpu_load.or(other.gpu_load);
        self.gpu_temp = self.gpu_temp.or(other.gpu_temp);
        self.ram_used_gb = self.ram_used_gb.or(other.ram_used_gb);
        self.ram_load = self.ram_load.or(other.ram_load);
        self.fps = self.fps.or(other.fps);
        self
    }
}

/// A plausible value or nothing (sensor apps report 0 or garbage for missing sensors now and then).
fn sane(v: f64, lo: f64, hi: f64) -> Option<f32> {
    (v.is_finite() && v >= lo && v <= hi).then_some(v as f32)
}

fn u32_at(b: &[u8], off: usize) -> Option<u32> {
    b.get(off..off + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn f64_at(b: &[u8], off: usize) -> Option<f64> {
    b.get(off..off + 8)
        .map(|s| f64::from_le_bytes(s.try_into().unwrap_or([0; 8])))
}

/// A NUL-terminated (or full-length) single-byte string.
fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

// ───────────────────────── RivaTuner Statistics Server ─────────────────────────

/// Layout of `RTSSSharedMemoryV2` (RTSS SDK, `RTSSSharedMemory.h`; the same offsets SteelClock's FPS widget uses).
mod rtss {
    pub const SIGNATURE: u32 = 0x5254_5353; // 'RTSS'
    pub const MIN_VERSION: u32 = 0x0002_0000;
    pub const OFF_VERSION: usize = 4;
    pub const OFF_ENTRY_SIZE: usize = 8;
    pub const OFF_ARR_OFFSET: usize = 12;
    pub const OFF_ARR_SIZE: usize = 16;
    pub const ENTRY_PID: usize = 0;
    pub const ENTRY_TIME0: usize = 268;
    pub const ENTRY_TIME1: usize = 272;
    pub const ENTRY_FRAMES: usize = 276;
    pub const MAX_APPS: u32 = 256;
    /// A measurement older than this (ms) belongs to a game that is no longer drawing.
    pub const STALE_MS: u32 = 2000;
}

/// How many bytes of RTSS's shared memory hold the application entries (they come after the OSD slots, which can
/// be several MB in newer versions); `None` when the header is not RTSS's.
pub fn rtss_extent(header: &[u8]) -> Option<usize> {
    if u32_at(header, 0)? != rtss::SIGNATURE || u32_at(header, rtss::OFF_VERSION)? < rtss::MIN_VERSION {
        return None;
    }
    let size = u32_at(header, rtss::OFF_ENTRY_SIZE)? as usize;
    let offset = u32_at(header, rtss::OFF_ARR_OFFSET)? as usize;
    let count = u32_at(header, rtss::OFF_ARR_SIZE)?.min(rtss::MAX_APPS) as usize;
    offset.checked_add(count.checked_mul(size)?)
}

/// Frame rate of the foreground process, from a copy of RTSS's shared memory; `None` when the window in front is
/// not one RTSS measures (RTSS also hooks browsers and chat apps, whose numbers would mislead on the desktop).
/// `now_ms` is `GetTickCount()`.
pub fn parse_rtss(mem: &[u8], foreground_pid: u32, now_ms: u32) -> Option<f32> {
    if u32_at(mem, 0)? != rtss::SIGNATURE || u32_at(mem, rtss::OFF_VERSION)? < rtss::MIN_VERSION {
        return None;
    }
    let size = u32_at(mem, rtss::OFF_ENTRY_SIZE)? as usize;
    let offset = u32_at(mem, rtss::OFF_ARR_OFFSET)? as usize;
    let count = u32_at(mem, rtss::OFF_ARR_SIZE)?.min(rtss::MAX_APPS) as usize;
    if size < rtss::ENTRY_FRAMES + 4 {
        return None;
    }
    if foreground_pid == 0 {
        return None;
    }
    for i in 0..count {
        let base = offset.checked_add(i.checked_mul(size)?)?;
        let Some(entry) = mem.get(base..base + size) else { break };
        let pid = u32_at(entry, rtss::ENTRY_PID)?;
        if pid != foreground_pid {
            continue;
        }
        let (t0, t1, frames) = (
            u32_at(entry, rtss::ENTRY_TIME0)?,
            u32_at(entry, rtss::ENTRY_TIME1)?,
            u32_at(entry, rtss::ENTRY_FRAMES)?,
        );
        let span = t1.wrapping_sub(t0);
        if span == 0 || span > 10_000 || now_ms.wrapping_sub(t1) > rtss::STALE_MS + span {
            continue;
        }
        if let Some(fps) = sane(1000.0 * frames as f64 / span as f64, 0.5, 5000.0) {
            return Some(fps);
        }
    }
    None
}

// ───────────────────────── HWiNFO ─────────────────────────

/// Layout of `HWiNFO_SENS_SM2` (HWiNFO SDK, packed structures).
mod hwinfo {
    pub const OFF_READING_SECTION: usize = 32;
    pub const OFF_READING_SIZE: usize = 36;
    pub const OFF_READING_COUNT: usize = 40;
    pub const HEADER: usize = 44;
    /// tReading, dwSensorIndex, dwReadingID, szLabelOrig[128], szLabelUser[128], szUnit[16], Value, Min, Max, Avg.
    pub const R_TYPE: usize = 0;
    pub const R_LABEL: usize = 12;
    pub const R_UNIT: usize = 12 + 128 + 128;
    pub const R_VALUE: usize = 12 + 128 + 128 + 16;
    pub const READING_MIN: usize = R_VALUE + 8;
    pub const T_TEMP: u32 = 1;
    pub const T_USAGE: u32 = 7;
    pub const T_OTHER: u32 = 8;
    pub const MAX_READINGS: u32 = 8192;
}

/// How well a HWiNFO temperature label stands for "the CPU temperature" (0 = best, `None` = not the CPU). The
/// package / Tctl sensors of the CPU come first, then the hottest core, then the motherboard's CPU sensor.
fn cpu_temp_rank(label: &str) -> Option<usize> {
    const RANKED: [&str; 9] = [
        "CPU Package",
        "CPU (Tctl/Tdie)",
        "Core (Tctl/Tdie)",
        "CPU Die (average)",
        "CPU (Tdie)",
        "CPU (Tctl)",
        "Core Max",
        "CPU",
        "CPU Temperature",
    ];
    RANKED.iter().position(|l| *l == label)
}

/// HWiNFO's signature: "HWiS" (the SDK compares the DWORD with a character constant, so accept both byte orders),
/// "DEAD" when HWiNFO stopped publishing.
fn hwinfo_signature_ok(mem: &[u8]) -> bool {
    matches!(mem.get(0..4), Some(b"HWiS") | Some(b"SiWH"))
}

/// Readings from a copy of HWiNFO's shared memory. Labels are matched on HWiNFO's original (English) labels.
pub fn parse_hwinfo(mem: &[u8]) -> Option<Readings> {
    if mem.len() < hwinfo::HEADER || !hwinfo_signature_ok(mem) {
        return None;
    }
    let offset = u32_at(mem, hwinfo::OFF_READING_SECTION)? as usize;
    let size = u32_at(mem, hwinfo::OFF_READING_SIZE)? as usize;
    let count = u32_at(mem, hwinfo::OFF_READING_COUNT)?.min(hwinfo::MAX_READINGS) as usize;
    if size < hwinfo::READING_MIN {
        return None;
    }
    let mut r = Readings::default();
    let mut ram_used_mb = None;
    let mut cpu_rank = usize::MAX;
    for i in 0..count {
        let base = offset.checked_add(i.checked_mul(size)?)?;
        let Some(e) = mem.get(base..base + size) else { break };
        let kind = u32_at(e, hwinfo::R_TYPE)?;
        let label = cstr(&e[hwinfo::R_LABEL..hwinfo::R_LABEL + 128]);
        let unit = cstr(&e[hwinfo::R_UNIT..hwinfo::R_UNIT + 16]);
        let value = f64_at(e, hwinfo::R_VALUE)?;
        let l = label.as_str();
        match kind {
            hwinfo::T_TEMP => {
                if let Some(rank) = cpu_temp_rank(l).filter(|rank| *rank < cpu_rank) {
                    if let Some(v) = sane(value, 1.0, 150.0) {
                        r.cpu_temp = Some(v);
                        cpu_rank = rank;
                    }
                } else if r.gpu_temp.is_none() && (l == "GPU Temperature" || l == "GPU Core Temperature") {
                    r.gpu_temp = sane(value, 1.0, 150.0);
                }
            }
            hwinfo::T_USAGE => {
                if r.cpu_load.is_none() && l == "Total CPU Usage" {
                    r.cpu_load = sane(value, 0.0, 100.0);
                } else if r.gpu_load.is_none()
                    && (l == "GPU Core Load" || l == "GPU Utilization" || l == "GPU D3D Usage")
                {
                    r.gpu_load = sane(value, 0.0, 100.0);
                } else if r.ram_load.is_none() && l == "Physical Memory Load" {
                    r.ram_load = sane(value, 0.0, 100.0);
                }
            }
            _ => {
                if ram_used_mb.is_none() && l == "Physical Memory Used" && unit == "MB" {
                    ram_used_mb = sane(value, 1.0, 1.0e8);
                } else if r.fps.is_none()
                    && kind == hwinfo::T_OTHER
                    && unit.eq_ignore_ascii_case("FPS")
                    && l.starts_with("Framerate")
                {
                    r.fps = sane(value, 0.5, 5000.0);
                }
            }
        }
    }
    // The sensor apps' "MB" are MiB; the designs show GiB, like the original (1024³ bytes).
    r.ram_used_gb = ram_used_mb.map(|mb| mb / 1024.0);
    Some(r)
}

// ───────────────────────── AIDA64 ─────────────────────────

/// Readings from AIDA64's shared memory text: `<sys><id>SCPUUTI</id><label>CPU Utilization</label><value>12</value></sys>…`.
pub fn parse_aida64(text: &str) -> Option<Readings> {
    let mut r = Readings::default();
    let mut ram_used_mb = None;
    let mut found = false;
    let mut rest = text;
    while let Some(i) = rest.find("<id>") {
        rest = &rest[i + 4..];
        let Some(end) = rest.find("</id>") else { break };
        let id = &rest[..end];
        let Some(vs) = rest.find("<value>") else { break };
        let after = &rest[vs + 7..];
        let Some(ve) = after.find("</value>") else { break };
        let value: f64 = match after[..ve].trim().replace(',', ".").parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        found = true;
        match id {
            "SCPUUTI" => r.cpu_load = r.cpu_load.or(sane(value, 0.0, 100.0)),
            "TCPUPKG" | "TCPU" | "TCPUDIO" | "TCC-1-1" => r.cpu_temp = r.cpu_temp.or(sane(value, 1.0, 150.0)),
            "TGPU1" | "TGPU1DIO" => r.gpu_temp = r.gpu_temp.or(sane(value, 1.0, 150.0)),
            "SGPU1UTI" => r.gpu_load = r.gpu_load.or(sane(value, 0.0, 100.0)),
            "SMEMUTI" => r.ram_load = r.ram_load.or(sane(value, 0.0, 100.0)),
            "SUSEDMEM" => ram_used_mb = ram_used_mb.or(sane(value, 1.0, 1.0e8)),
            "SRTSSFPS" => r.fps = r.fps.or(sane(value, 0.5, 5000.0)),
            _ => {}
        }
    }
    // The sensor apps' "MB" are MiB; the designs show GiB, like the original (1024³ bytes).
    r.ram_used_gb = ram_used_mb.map(|mb| mb / 1024.0);
    found.then_some(r)
}

// ───────────────────────── MSI Afterburner ─────────────────────────

/// Layout of `MAHMSharedMemory` (MSI Afterburner SDK, `MAHMSharedMemory.h`, version 2.0).
mod mahm {
    pub const SIGNATURE: &[u8; 4] = b"MHAM"; // the DWORD 'MAHM', little-endian
    pub const OFF_HEADER_SIZE: usize = 8;
    pub const OFF_NUM_ENTRIES: usize = 12;
    pub const OFF_ENTRY_SIZE: usize = 16;
    pub const HEADER_MIN: usize = 20;
    /// szSrcName[260], szSrcUnits[260], three more strings of 260, then data (float).
    pub const E_NAME: usize = 0;
    pub const E_UNITS: usize = 260;
    pub const E_DATA: usize = 5 * 260;
    pub const ENTRY_MIN: usize = E_DATA + 4;
    pub const MAX_ENTRIES: u32 = 1024;
}

/// The size of the shared memory from its header, so only that much is copied.
pub fn mahm_extent(header: &[u8]) -> Option<usize> {
    if header.get(0..4)? != mahm::SIGNATURE {
        return None;
    }
    let head = u32_at(header, mahm::OFF_HEADER_SIZE)? as usize;
    let count = u32_at(header, mahm::OFF_NUM_ENTRIES)?.min(mahm::MAX_ENTRIES) as usize;
    let size = u32_at(header, mahm::OFF_ENTRY_SIZE)? as usize;
    head.checked_add(count.checked_mul(size)?)
}

/// Readings from a copy of MSI Afterburner's shared memory; sources are found by their English names.
pub fn parse_mahm(mem: &[u8]) -> Option<Readings> {
    if mem.len() < mahm::HEADER_MIN || mem.get(0..4)? != mahm::SIGNATURE {
        return None;
    }
    let head = u32_at(mem, mahm::OFF_HEADER_SIZE)? as usize;
    let count = u32_at(mem, mahm::OFF_NUM_ENTRIES)?.min(mahm::MAX_ENTRIES) as usize;
    let size = u32_at(mem, mahm::OFF_ENTRY_SIZE)? as usize;
    if size < mahm::ENTRY_MIN {
        return None;
    }
    let mut r = Readings::default();
    let mut core_max: Option<f32> = None;
    for i in 0..count {
        let base = head.checked_add(i.checked_mul(size)?)?;
        let Some(e) = mem.get(base..base + size) else { break };
        let name = cstr(&e[mahm::E_NAME..mahm::E_NAME + 260]);
        let units = cstr(&e[mahm::E_UNITS..mahm::E_UNITS + 260]);
        let raw = f32::from_le_bytes(e[mahm::E_DATA..mahm::E_DATA + 4].try_into().ok()?) as f64;
        // Afterburner marks "no data" with FLT_MAX; Fahrenheit is a display choice of the user.
        let celsius = if units.ends_with('F') { (raw - 32.0) / 1.8 } else { raw };
        match name.as_str() {
            "CPU temperature" => r.cpu_temp = r.cpu_temp.or(sane(celsius, 1.0, 150.0)),
            "GPU temperature" => r.gpu_temp = r.gpu_temp.or(sane(celsius, 1.0, 150.0)),
            "CPU usage" => r.cpu_load = r.cpu_load.or(sane(raw, 0.0, 100.0)),
            "GPU usage" => r.gpu_load = r.gpu_load.or(sane(raw, 0.0, 100.0)),
            "Framerate" => r.fps = r.fps.or(sane(raw, 0.5, 5000.0)),
            n if n.starts_with("CPU") && n.ends_with(" temperature") && n[3..n.len() - 12].parse::<u32>().is_ok() => {
                // Per-core sensors ("CPU1 temperature" …): the hottest, if there is no package value.
                if let Some(v) = sane(celsius, 1.0, 150.0) {
                    core_max = Some(core_max.map_or(v, |m| m.max(v)));
                }
            }
            _ => {}
        }
    }
    r.cpu_temp = r.cpu_temp.or(core_max);
    Some(r)
}

// ───────────────────────── Core Temp ─────────────────────────

/// Layout of `CoreTempMappingObjectEx` (Core Temp SDK, `CoreTempSharedDataEx`, 4-byte alignment).
mod coretemp {
    pub const OFF_TJMAX: usize = 1024;
    pub const OFF_CORE_COUNT: usize = 1536;
    pub const OFF_CPU_COUNT: usize = 1540;
    pub const OFF_TEMP: usize = 1544;
    pub const OFF_FAHRENHEIT: usize = 2684;
    pub const OFF_DELTA: usize = 2685;
    /// The original structure ends here; version 2 adds TDP and power behind it.
    pub const SIZE: usize = 2688;
}

/// The CPU temperature from a copy of Core Temp's shared memory: the hottest core.
pub fn parse_coretemp(mem: &[u8]) -> Option<Readings> {
    if mem.len() < coretemp::SIZE {
        return None;
    }
    let cores = u32_at(mem, coretemp::OFF_CORE_COUNT)? as usize;
    let cpus = u32_at(mem, coretemp::OFF_CPU_COUNT)? as usize;
    let fahrenheit = mem[coretemp::OFF_FAHRENHEIT] != 0;
    let delta = mem[coretemp::OFF_DELTA] != 0;
    let mut hottest: Option<f32> = None;
    for cpu in 0..cpus.min(128) {
        let tjmax = u32_at(mem, coretemp::OFF_TJMAX + 4 * cpu)? as f64;
        for core in 0..cores.min(256) {
            let i = cpu * cores + core;
            if i >= 256 {
                break;
            }
            let b = coretemp::OFF_TEMP + 4 * i;
            let raw = f32::from_le_bytes(mem[b..b + 4].try_into().ok()?) as f64;
            let mut t = if delta { tjmax - raw } else { raw };
            if fahrenheit {
                t = (t - 32.0) / 1.8;
            }
            if let Some(v) = sane(t, 1.0, 150.0) {
                hottest = Some(hottest.map_or(v, |h| h.max(v)));
            }
        }
    }
    hottest.map(|t| Readings { cpu_temp: Some(t), ..Readings::default() })
}

// ───────────────────────── LibreHardwareMonitor ─────────────────────────

/// The leading number of an LHM value such as "56.0 °C" or "12,5 %".
fn lhm_number(s: &str) -> Option<f64> {
    let t: String = s
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',' || *c == '-')
        .collect();
    t.replace(',', ".").parse().ok()
}

/// The body of an HTTP response whose status line says 200, else `None`.
pub fn http_ok_body(response: &[u8]) -> Option<&[u8]> {
    let line_end = response.windows(2).position(|w| w == b"\r\n")?;
    let mut status = response[..line_end].split(|b| *b == b' ');
    if !status.next()?.starts_with(b"HTTP/1.") || status.next()? != b"200" {
        return None;
    }
    let start = response.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
    Some(&response[start..])
}

/// Readings from LibreHardwareMonitor's (or OpenHardwareMonitor's) `data.json` tree.
///
/// LibreHardwareMonitor names each sensor (`SensorId` "/amdcpu/0/temperature/2", `Type` "Temperature").
/// OpenHardwareMonitor's tree has neither: there the hardware is known from its icon (`ImageURL` ".../cpu.png") and
/// the kind from the group the sensor is in ("Temperatures", "Load", "Data"), and an equivalent id is made up.
pub fn parse_lhm(json: &serde_json::Value) -> Option<Readings> {
    struct Sensor {
        id: String,
        text: String,
        kind: String,
        value: f64,
    }
    fn hardware_of(node: &serde_json::Value) -> Option<&'static str> {
        let icon = node.get("ImageURL")?.as_str()?.to_ascii_lowercase();
        let file = icon.rsplit('/').next().unwrap_or("");
        // Hardware icons; a group's icon (load.png, temperature.png …) keeps the hardware of its parent.
        Some(match file {
            "cpu.png" => "cpu",
            "nvidia.png" | "ati.png" | "amd.png" | "gpu.png" => "gpu",
            "ram.png" => "ram",
            "mainboard.png" | "chip.png" | "hdd.png" | "nic.png" | "battery.png" | "computer.png" => "other",
            _ => return None,
        })
    }
    fn kind_of_group(text: &str) -> &'static str {
        match text {
            "Temperatures" => "Temperature",
            "Load" => "Load",
            "Data" => "Data",
            _ => "",
        }
    }
    fn walk(node: &serde_json::Value, depth: usize, hw: &str, group: &str, out: &mut Vec<Sensor>) {
        if depth > 16 || out.len() > 4096 {
            return;
        }
        let text = node.get("Text").and_then(|v| v.as_str()).unwrap_or("");
        let id = node.get("SensorId").and_then(|v| v.as_str()).unwrap_or("");
        let value = node.get("Value").and_then(|v| v.as_str()).and_then(lhm_number);
        let children = node.get("Children").and_then(|v| v.as_array()).filter(|c| !c.is_empty());
        if let Some(value) = value {
            if !id.is_empty() {
                out.push(Sensor {
                    id: id.to_ascii_lowercase(),
                    text: text.to_owned(),
                    kind: node.get("Type").and_then(|v| v.as_str()).unwrap_or("").to_owned(),
                    value,
                });
            } else if children.is_none() && !group.is_empty() && hw != "other" {
                out.push(Sensor {
                    id: format!("/{hw}/ohm"),
                    text: text.to_owned(),
                    kind: group.to_owned(),
                    value,
                });
            }
        }
        if let Some(children) = children {
            let hw = hardware_of(node).unwrap_or(hw);
            let group = kind_of_group(text);
            for child in children {
                walk(child, depth + 1, hw, group, out);
            }
        }
    }
    let mut sensors = Vec::new();
    walk(json, 0, "other", "", &mut sensors);
    if sensors.is_empty() {
        return None;
    }
    let cpu = |s: &&Sensor| s.id.contains("cpu/") && !s.id.contains("gpu");
    let gpu = |s: &&Sensor| s.id.starts_with("/gpu");
    // The preferred sensor by name, else the first of the kind.
    let pick = |filter: &dyn Fn(&&Sensor) -> bool, kind: &str, names: &[&str]| -> Option<f64> {
        let of_kind: Vec<&Sensor> = sensors.iter().filter(|s| filter(s) && s.kind == kind).collect();
        names
            .iter()
            .find_map(|n| of_kind.iter().find(|s| s.text.contains(n)))
            .or(of_kind.first())
            .map(|s| s.value)
    };
    let mem_used = sensors
        .iter()
        .find(|s| s.id.contains("/ram/") && s.kind == "Data" && s.text.contains("Used"))
        .map(|s| s.value);
    let mem_load = sensors
        .iter()
        .find(|s| s.id.contains("/ram/") && s.kind == "Load")
        .map(|s| s.value);
    Some(Readings {
        cpu_load: pick(&cpu, "Load", &["CPU Total"]).and_then(|v| sane(v, 0.0, 100.0)),
        cpu_temp: pick(&cpu, "Temperature", &["Package", "Tctl", "Tdie", "Core Average"])
            .and_then(|v| sane(v, 1.0, 150.0)),
        gpu_load: pick(&gpu, "Load", &["GPU Core", "D3D 3D"]).and_then(|v| sane(v, 0.0, 100.0)),
        gpu_temp: pick(&gpu, "Temperature", &["GPU Core", "GPU Hot Spot"]).and_then(|v| sane(v, 1.0, 150.0)),
        // LHM reports memory in GB of 2^30 bytes, the unit the designs show.
        ram_used_gb: mem_used.and_then(|v| sane(v, 0.01, 1.0e6)),
        ram_load: mem_load.and_then(|v| sane(v, 0.0, 100.0)),
        fps: None,
    })
}

// ───────────────────────── AMD Display Library ─────────────────────────

/// Sensor numbers of ADL's sensor log (`ADL_PMLOG_SENSORS` in the ADL SDK's `adl_defines.h`).
mod pmlog {
    pub const SENSORS: usize = 256;
    pub const TEMPERATURE_EDGE: usize = 8;
    pub const TEMPERATURE_GFX: usize = 28;
}

/// One adapter as ADL lists it. ADL lists every GPU once per display output, under several indices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdlAdapter {
    pub index: i32,
    pub present: bool,
    /// `ADL_ASIC_DISCRETE`: a graphics card, not the GPU built into the processor.
    pub discrete: bool,
}

/// The adapter whose temperature the OLED shows: the first graphics card, or the integrated GPU when there is none.
pub fn adl_pick(adapters: &[AdlAdapter]) -> Option<i32> {
    let present = || adapters.iter().filter(|a| a.present);
    present()
        .find(|a| a.discrete)
        .or_else(|| present().next())
        .map(|a| a.index)
}

/// The GPU temperature in ADL's sensor log (`[supported, value]` per sensor): the edge sensor, the figure AMD's own
/// software shows. An integrated GPU has none and reports its graphics block instead.
pub fn adl_gpu_temp(log: &[[i32; 2]]) -> Option<f32> {
    [pmlog::TEMPERATURE_EDGE, pmlog::TEMPERATURE_GFX]
        .into_iter()
        .filter_map(|i| log.get(i))
        .find(|s| s[0] != 0)
        .and_then(|s| sane(s[1] as f64, 1.0, 150.0))
}

/// The memory a CPU-load sample needs: idle, kernel (includes idle) and user time from `GetSystemTimes`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CpuTimes {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

/// Load in percent between two samples.
pub fn cpu_load(prev: CpuTimes, now: CpuTimes) -> Option<f32> {
    let idle = now.idle.checked_sub(prev.idle)?;
    let total = now.kernel.checked_sub(prev.kernel)? + now.user.checked_sub(prev.user)?;
    (total > 0).then(|| (100.0 * (1.0 - idle as f64 / total as f64)).clamp(0.0, 100.0) as f32)
}

/// Keeps the last two minutes of load for the History style.
pub const HISTORY: usize = 120;

fn push_history(h: &mut Vec<f32>, v: Option<f32>) {
    if let Some(v) = v {
        h.push(v);
        if h.len() > HISTORY {
            h.remove(0);
        }
    }
}

/// Combine GxOled's own measurements (first) with the sensor apps (in the order given) into what the OLED shows.
pub fn combine(
    native: &Readings,
    apps: &[Readings],
    ram_total_gb: Option<f32>,
    show_fps: bool,
    history: &mut (Vec<f32>, Vec<f32>),
) -> HwStats {
    let mut all = native.clone();
    for r in apps {
        all = all.or(r);
    }
    push_history(&mut history.0, all.cpu_load);
    push_history(&mut history.1, all.gpu_load);
    HwStats {
        cpu_load: all.cpu_load,
        cpu_temp: all.cpu_temp,
        gpu_load: all.gpu_load,
        gpu_temp: all.gpu_temp,
        ram_used_gb: all.ram_used_gb,
        ram_total_gb,
        ram_load: all.ram_load,
        fps: all.fps,
        show_fps,
        cpu_history: history.0.clone(),
        gpu_history: history.1.clone(),
    }
}

#[cfg(target_os = "windows")]
pub use win::Monitor;

#[cfg(target_os = "windows")]
mod win {
    use super::*;
    use crate::widgets::MonitorSettings;
    use std::io::{Read, Write};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, FILETIME, HMODULE},
        System::{
            LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
            Memory::{
                FILE_MAP_READ, GetProcessHeap, HeapAlloc, MEM_COMMIT, MEMORY_BASIC_INFORMATION, MapViewOfFile,
                OpenFileMappingW, PAGE_GUARD, PAGE_NOACCESS, UnmapViewOfFile, VirtualQuery,
            },
            Performance::{
                PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
                PdhGetFormattedCounterArrayW, PdhOpenQueryW,
            },
            SystemInformation::{GetTickCount, GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::GetSystemTimes,
        },
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// A read-only copy of a named shared memory, at most `limit` bytes, or fewer when `extent` reads from the
    /// first bytes how many are needed. Only committed, readable pages are copied: the region Windows reports for
    /// the view bounds the copy, so a short or partly reserved mapping (another program can create one under the
    /// same name) is never read past its end.
    fn read_mapping(name: &str, limit: usize, extent: Option<fn(&[u8]) -> Option<usize>>) -> Option<Vec<u8>> {
        unsafe {
            let handle = OpenFileMappingW(FILE_MAP_READ, 0, wide(name).as_ptr());
            if handle.is_null() {
                return None;
            }
            let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, 0);
            let result = if view.Value.is_null() {
                None
            } else {
                let mut info: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
                let ok = VirtualQuery(view.Value, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) != 0
                    && info.State == MEM_COMMIT
                    && info.Protect & (PAGE_NOACCESS | PAGE_GUARD) == 0;
                let mut len = if ok { info.RegionSize.min(limit) } else { 0 };
                let copy = |n: usize| {
                    // The other program writes while we copy: copy bytes, never form a slice over shared memory.
                    let mut v = Vec::<u8>::with_capacity(n);
                    std::ptr::copy_nonoverlapping(view.Value as *const u8, v.as_mut_ptr(), n);
                    v.set_len(n);
                    v
                };
                if let Some(extent) = extent.filter(|_| len > 0) {
                    let header = copy(len.min(64));
                    len = extent(&header).map_or(0, |need| need.min(len));
                }
                let result = (len > 0).then(|| copy(len));
                UnmapViewOfFile(view);
                result
            };
            CloseHandle(handle);
            result
        }
    }

    fn filetime(f: FILETIME) -> u64 {
        ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
    }

    fn cpu_times() -> Option<CpuTimes> {
        let mut t = [FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        }; 3];
        let ok = unsafe { GetSystemTimes(&mut t[0], &mut t[1], &mut t[2]) } != 0;
        ok.then(|| CpuTimes {
            idle: filetime(t[0]),
            kernel: filetime(t[1]),
            user: filetime(t[2]),
        })
    }

    /// (used GB, total GB, load %), in GB of 1024³ bytes like the original's designs (a 32 GiB PC shows "32GB").
    fn memory() -> Option<(f32, f32, f32)> {
        let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 || m.ullTotalPhys == 0 {
            return None;
        }
        const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
        let total = m.ullTotalPhys as f64 / GIB;
        let used = m.ullTotalPhys.saturating_sub(m.ullAvailPhys) as f64 / GIB;
        Some((used as f32, total as f32, m.dwMemoryLoad as f32))
    }

    fn foreground_pid() -> u32 {
        let mut pid = 0u32;
        unsafe {
            let hwnd = GetForegroundWindow();
            if !hwnd.is_null() {
                GetWindowThreadProcessId(hwnd, &mut pid);
            }
        }
        pid
    }

    /// The NVIDIA management library of the installed driver, loaded and initialised once per run (never unloaded:
    /// NVML is meant to stay initialised, and a new System Monitor reuses it).
    struct Nvml {
        _lib: HMODULE,
        device: *mut core::ffi::c_void,
        temperature: unsafe extern "C" fn(*mut core::ffi::c_void, u32, *mut u32) -> i32,
        utilization: unsafe extern "C" fn(*mut core::ffi::c_void, *mut [u32; 2]) -> i32,
    }

    // SAFETY: NVML's functions are thread-safe (NVML API reference, "Thread safety"); the handle is only passed to them.
    unsafe impl Send for Nvml {}
    unsafe impl Sync for Nvml {}

    static NVML: std::sync::OnceLock<Option<Nvml>> = std::sync::OnceLock::new();

    impl Nvml {
        fn get() -> Option<&'static Nvml> {
            NVML.get_or_init(Nvml::load).as_ref()
        }

        fn load() -> Option<Nvml> {
            unsafe {
                // System32 only: a nvml.dll next to GxOled or in the current folder is never loaded.
                let lib = LoadLibraryExW(
                    wide("nvml.dll").as_ptr(),
                    std::ptr::null_mut(),
                    LOAD_LIBRARY_SEARCH_SYSTEM32,
                );
                if lib.is_null() {
                    return None;
                }
                let sym = |name: &[u8]| GetProcAddress(lib, name.as_ptr());
                let init: unsafe extern "C" fn() -> i32 = std::mem::transmute(sym(b"nvmlInit_v2\0")?);
                let handle: unsafe extern "C" fn(u32, *mut *mut core::ffi::c_void) -> i32 =
                    std::mem::transmute(sym(b"nvmlDeviceGetHandleByIndex_v2\0")?);
                let temperature = std::mem::transmute(sym(b"nvmlDeviceGetTemperature\0")?);
                let utilization = std::mem::transmute(sym(b"nvmlDeviceGetUtilizationRates\0")?);
                if init() != 0 {
                    return None;
                }
                let mut device = std::ptr::null_mut();
                if handle(0, &mut device) != 0 || device.is_null() {
                    return None;
                }
                Some(Nvml {
                    _lib: lib,
                    device,
                    temperature,
                    utilization,
                })
            }
        }

        fn read(&self) -> Readings {
            let mut t = 0u32;
            let mut u = [0u32; 2];
            unsafe {
                Readings {
                    gpu_temp: ((self.temperature)(self.device, 0, &mut t) == 0)
                        .then_some(t as f64)
                        .and_then(|v| sane(v, 1.0, 150.0)),
                    gpu_load: ((self.utilization)(self.device, &mut u) == 0)
                        .then_some(u[0] as f64)
                        .and_then(|v| sane(v, 0.0, 100.0)),
                    ..Readings::default()
                }
            }
        }
    }

    /// `AdapterInfo` of the ADL SDK (`adl_structures.h`, Windows layout). Every field is needed for the layout,
    /// only a few are read.
    #[repr(C)]
    #[allow(dead_code)]
    struct AdlAdapterInfo {
        size: i32,
        index: i32,
        udid: [u8; 256],
        bus: i32,
        device: i32,
        function: i32,
        vendor: i32,
        name: [u8; 256],
        display_name: [u8; 256],
        present: i32,
        exist: i32,
        driver_path: [u8; 256],
        driver_path_ext: [u8; 256],
        pnp: [u8; 256],
        os_display_index: i32,
    }

    /// `ADLPMLogDataOutput` of the ADL SDK: `[supported, value]` per sensor.
    #[repr(C)]
    struct AdlPmLog {
        size: i32,
        sensors: [[i32; 2]; pmlog::SENSORS],
    }

    const _: () = assert!(std::mem::size_of::<AdlAdapterInfo>() == 1572 && std::mem::size_of::<AdlPmLog>() == 2052);

    type AdlContext = *mut core::ffi::c_void;
    type AdlAlloc = unsafe extern "system" fn(i32) -> *mut core::ffi::c_void;

    /// `ADL2_Main_Control_Create` requires an allocator for the answers ADL returns in memory of its own. None of the
    /// calls made here returns such an answer, so nothing allocated here needs to be freed.
    unsafe extern "system" fn adl_alloc(size: i32) -> *mut core::ffi::c_void {
        unsafe { HeapAlloc(GetProcessHeap(), 0, size.max(0) as usize) }
    }

    /// The AMD Display Library of the installed Radeon driver, loaded and initialised once per run like NVML. Only
    /// its sensor log is read; nothing is changed on the card.
    struct Adl {
        _lib: HMODULE,
        context: AdlContext,
        adapter: i32,
        query: unsafe extern "C" fn(AdlContext, i32, *mut AdlPmLog) -> i32,
        /// One query at a time: a System Monitor that is being replaced can still be reading (`native.rs`).
        lock: std::sync::Mutex<()>,
    }

    // SAFETY: the context is only passed to ADL, and the queries on it are serialised by `lock`.
    unsafe impl Send for Adl {}
    unsafe impl Sync for Adl {}

    static ADL: std::sync::OnceLock<Option<Adl>> = std::sync::OnceLock::new();

    impl Adl {
        fn get() -> Option<&'static Adl> {
            ADL.get_or_init(Adl::load).as_ref()
        }

        fn load() -> Option<Adl> {
            unsafe {
                // System32 only, like nvml.dll. The 64-bit driver's name; a 32-bit build finds nothing and shows --.
                let lib = LoadLibraryExW(
                    wide("atiadlxx.dll").as_ptr(),
                    std::ptr::null_mut(),
                    LOAD_LIBRARY_SEARCH_SYSTEM32,
                );
                if lib.is_null() {
                    return None;
                }
                let sym = |name: &[u8]| GetProcAddress(lib, name.as_ptr());
                let create: unsafe extern "C" fn(AdlAlloc, i32, *mut AdlContext) -> i32 =
                    std::mem::transmute(sym(b"ADL2_Main_Control_Create\0")?);
                let destroy: unsafe extern "C" fn(AdlContext) -> i32 =
                    std::mem::transmute(sym(b"ADL2_Main_Control_Destroy\0")?);
                let count: unsafe extern "C" fn(AdlContext, *mut i32) -> i32 =
                    std::mem::transmute(sym(b"ADL2_Adapter_NumberOfAdapters_Get\0")?);
                let info: unsafe extern "C" fn(AdlContext, *mut AdlAdapterInfo, i32) -> i32 =
                    std::mem::transmute(sym(b"ADL2_Adapter_AdapterInfo_Get\0")?);
                let asic: unsafe extern "C" fn(AdlContext, i32, *mut i32, *mut i32) -> i32 =
                    std::mem::transmute(sym(b"ADL2_Adapter_ASICFamilyType_Get\0")?);
                let query = std::mem::transmute(sym(b"ADL2_New_QueryPMLogData_Get\0")?);
                let mut context = std::ptr::null_mut();
                // 1: list only the connected adapters.
                if create(adl_alloc, 1, &mut context) != 0 || context.is_null() {
                    return None;
                }
                let adapter = (|| {
                    let mut n = 0;
                    if count(context, &mut n) != 0 || !(1..=64).contains(&n) {
                        return None;
                    }
                    let mut list: Vec<AdlAdapterInfo> = (0..n).map(|_| std::mem::zeroed()).collect();
                    let bytes = n * std::mem::size_of::<AdlAdapterInfo>() as i32;
                    if info(context, list.as_mut_ptr(), bytes) != 0 {
                        return None;
                    }
                    let adapters: Vec<AdlAdapter> = list
                        .iter()
                        .map(|a| {
                            let (mut types, mut valid) = (0, 0);
                            let ok = asic(context, a.index, &mut types, &mut valid) == 0;
                            AdlAdapter {
                                index: a.index,
                                present: a.present != 0,
                                discrete: ok && types & valid & 1 != 0, // ADL_ASIC_DISCRETE
                            }
                        })
                        .collect();
                    adl_pick(&adapters)
                })();
                let Some(adapter) = adapter else {
                    destroy(context);
                    return None;
                };
                Some(Adl {
                    _lib: lib,
                    context,
                    adapter,
                    query,
                    lock: std::sync::Mutex::new(()),
                })
            }
        }

        fn read(&self) -> Readings {
            let _one = self.lock.lock().unwrap_or_else(|e| e.into_inner());
            let mut log: AdlPmLog = unsafe { std::mem::zeroed() };
            log.size = std::mem::size_of::<AdlPmLog>() as i32;
            let ok = unsafe { (self.query)(self.context, self.adapter, &mut log) } == 0;
            Readings {
                gpu_temp: if ok { adl_gpu_temp(&log.sensors) } else { None },
                ..Readings::default()
            }
        }
    }

    /// GPU load of any vendor: the sum of the "3D" engine utilization of all processes (Windows 10 1709+).
    struct GpuCounter {
        query: *mut core::ffi::c_void,
        counter: *mut core::ffi::c_void,
    }

    impl GpuCounter {
        fn open() -> Option<GpuCounter> {
            unsafe {
                let mut query = std::ptr::null_mut();
                if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                    return None;
                }
                let mut counter = std::ptr::null_mut();
                let path = wide("\\GPU Engine(*engtype_3D)\\Utilization Percentage");
                if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
                    PdhCloseQuery(query);
                    return None;
                }
                PdhCollectQueryData(query);
                Some(GpuCounter { query, counter })
            }
        }

        fn read(&self) -> Option<f32> {
            unsafe {
                if PdhCollectQueryData(self.query) != 0 {
                    return None;
                }
                let (mut size, mut count) = (0u32, 0u32);
                PdhGetFormattedCounterArrayW(
                    self.counter,
                    PDH_FMT_DOUBLE,
                    &mut size,
                    &mut count,
                    std::ptr::null_mut(),
                );
                if size == 0 || size > 4 << 20 {
                    return None;
                }
                // u64 storage keeps the items (which hold pointers and doubles) aligned.
                let mut buf = vec![0u64; (size as usize).div_ceil(8)];
                let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
                if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, items) != 0 {
                    return None;
                }
                // PDH_CSTATUS_VALID_DATA (0) and PDH_CSTATUS_NEW_DATA (1) are valid values.
                let valid: Vec<f64> = std::slice::from_raw_parts(items, count as usize)
                    .iter()
                    .filter(|i| i.FmtValue.CStatus <= 1)
                    .map(|i| i.FmtValue.Anonymous.doubleValue)
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .collect();
                // No valid instance is "unknown" (--), not 0 %.
                (!valid.is_empty()).then(|| valid.iter().sum::<f64>().clamp(0.0, 100.0) as f32)
            }
        }
    }

    impl Drop for GpuCounter {
        fn drop(&mut self) {
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }

    /// LibreHardwareMonitor's web server on this PC. Connection refused (not running) costs a moment only, and
    /// after a failure the next attempt waits 10 seconds.
    fn lhm_json() -> Option<serde_json::Value> {
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], 8085));
        let mut stream = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(150)).ok()?;
        stream.set_read_timeout(Some(Duration::from_millis(600))).ok()?;
        stream.set_write_timeout(Some(Duration::from_millis(300))).ok()?;
        stream
            .write_all(b"GET /data.json HTTP/1.0\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .ok()?;
        // One overall deadline: a server that sends slowly cannot keep the monitor thread busy.
        let deadline = Instant::now() + Duration::from_millis(1500);
        let mut body = Vec::new();
        let mut buf = [0u8; 16 * 1024];
        loop {
            if Instant::now() > deadline || body.len() > 4 << 20 {
                return None;
            }
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => body.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return None,
            }
        }
        http_ok_body(&body).and_then(|json| serde_json::from_slice(json).ok())
    }

    /// Samples everything the settings allow, once a second.
    pub struct Monitor {
        settings: MonitorSettings,
        prev_cpu: Option<CpuTimes>,
        gpu_counter: Option<GpuCounter>,
        gpu_counter_tried: bool,
        lhm_retry: Instant,
        history: (Vec<f32>, Vec<f32>),
    }

    impl Monitor {
        pub fn new(settings: MonitorSettings) -> Monitor {
            Monitor {
                settings,
                prev_cpu: cpu_times(),
                gpu_counter: None,
                gpu_counter_tried: false,
                lhm_retry: Instant::now(),
                history: (Vec::new(), Vec::new()),
            }
        }

        pub fn sample(&mut self) -> HwStats {
            let now = cpu_times();
            let mut native = Readings {
                cpu_load: self.prev_cpu.zip(now).and_then(|(a, b)| cpu_load(a, b)),
                ..Readings::default()
            };
            self.prev_cpu = now.or(self.prev_cpu);
            let mem = memory();
            if let Some((used, _, load)) = mem {
                native.ram_used_gb = Some(used);
                native.ram_load = Some(load);
            }
            if let Some(n) = Nvml::get() {
                native = native.or(&n.read());
            }
            // A Radeon's temperature from AMD's driver; not even loaded when NVIDIA's already gave one.
            if native.gpu_temp.is_none() {
                if let Some(a) = Adl::get() {
                    native = native.or(&a.read());
                }
            }
            if native.gpu_load.is_none() {
                if !self.gpu_counter_tried {
                    self.gpu_counter_tried = true;
                    self.gpu_counter = GpuCounter::open();
                }
                native.gpu_load = self.gpu_counter.as_ref().and_then(GpuCounter::read);
            }
            let s = self.settings;
            let mut apps = Vec::new();
            if s.rtss {
                if let Some(mem) = read_mapping("RTSSSharedMemoryV2", 32 << 20, Some(rtss_extent)) {
                    let fps = parse_rtss(&mem, foreground_pid(), unsafe { GetTickCount() });
                    apps.push(Readings {
                        fps,
                        ..Readings::default()
                    });
                }
            }
            if s.rtss {
                if let Some(r) = read_mapping("MAHMSharedMemory", 4 << 20, Some(mahm_extent)).and_then(|m| parse_mahm(&m)) {
                    apps.push(r);
                }
            }
            if s.coretemp {
                if let Some(r) = read_mapping("CoreTempMappingObjectEx", coretemp::SIZE, None).and_then(|m| parse_coretemp(&m)) {
                    apps.push(r);
                }
            }
            if s.hwinfo {
                // HWiNFO started without administrator rights publishes in the session, not in Global\.
                let mem = read_mapping("Global\\HWiNFO_SENS_SM2", 16 << 20, None)
                    .or_else(|| read_mapping("HWiNFO_SENS_SM2", 16 << 20, None));
                if let Some(r) = mem.and_then(|m| parse_hwinfo(&m)) {
                    apps.push(r);
                }
            }
            if s.aida64 {
                if let Some(r) = read_mapping("AIDA64_SensorValues", 1 << 20, None).and_then(|m| parse_aida64(&cstr(&m))) {
                    apps.push(r);
                }
            }
            if s.lhm && Instant::now() >= self.lhm_retry {
                match lhm_json().as_ref().and_then(parse_lhm) {
                    Some(r) => apps.push(r),
                    None => self.lhm_retry = Instant::now() + Duration::from_secs(10),
                }
            }
            combine(&native, &apps, mem.map(|m| m.1), s.show_fps, &mut self.history)
        }
    }

    // SAFETY: the NVML handle and the PDH query are used only by the thread that owns the Monitor.
    unsafe impl Send for Monitor {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(b: &mut [u8], off: usize, v: u32) {
        b[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    #[test]
    fn rtss_picks_the_foreground_game() {
        let (entry, offset, n) = (512usize, 128usize, 3usize);
        let mut mem = vec![0u8; offset + entry * n];
        put(&mut mem, 0, 0x5254_5353);
        put(&mut mem, 4, 0x0002_0013);
        put(&mut mem, 8, entry as u32);
        put(&mut mem, 12, offset as u32);
        put(&mut mem, 16, n as u32);
        let app = |mem: &mut Vec<u8>, i: usize, pid: u32, t1: u32, frames: u32| {
            let b = offset + i * entry;
            put(mem, b, pid);
            put(mem, b + 268, t1 - 1000);
            put(mem, b + 272, t1);
            put(mem, b + 276, frames);
        };
        app(&mut mem, 0, 100, 50_000, 60);
        app(&mut mem, 1, 200, 49_900, 144);
        assert_eq!(parse_rtss(&mem, 200, 50_100), Some(144.0), "the game in front");
        assert_eq!(parse_rtss(&mem, 100, 50_100), Some(60.0));
        assert_eq!(parse_rtss(&mem, 999, 50_100), None, "nothing measured in front (desktop, browser)");
        assert_eq!(parse_rtss(&mem, 0, 50_100), None);
        assert_eq!(rtss_extent(&mem), Some(offset + entry * n));
        assert_eq!(parse_rtss(&mem, 200, 90_000), None, "stale numbers are dropped");
        put(&mut mem, 0, 0x4445_4144);
        assert_eq!(parse_rtss(&mem, 200, 50_100), None, "not RTSS");
        assert_eq!(rtss_extent(&mem), None);
        assert_eq!(parse_rtss(&mem[..10], 200, 50_100), None, "short");
    }

    #[test]
    fn hwinfo_readings_are_found_by_label() {
        let (size, offset) = (hwinfo::READING_MIN + 256, 64usize);
        let rows: [(u32, &str, &str, f64); 7] = [
            (1, "CPU Package", "°C", 56.2),
            (1, "GPU Temperature", "°C", 61.8),
            (7, "Total CPU Usage", "%", 38.0),
            (7, "GPU Core Load", "%", 84.0),
            (7, "Physical Memory Load", "%", 57.0),
            (0, "Physical Memory Used", "MB", 17_548.0),
            (8, "Framerate (Presented)", "FPS", 143.7),
        ];
        let mut mem = vec![0u8; offset + size * rows.len()];
        mem[0..4].copy_from_slice(b"SiWH");
        put(&mut mem, 32, offset as u32);
        put(&mut mem, 36, size as u32);
        put(&mut mem, 40, rows.len() as u32);
        for (i, (kind, label, unit, value)) in rows.iter().enumerate() {
            let b = offset + i * size;
            put(&mut mem, b, *kind);
            mem[b + 12..b + 12 + label.len()].copy_from_slice(label.as_bytes());
            mem[b + hwinfo::R_UNIT..b + hwinfo::R_UNIT + unit.len()].copy_from_slice(unit.as_bytes());
            mem[b + hwinfo::R_VALUE..b + hwinfo::R_VALUE + 8].copy_from_slice(&value.to_le_bytes());
        }
        let r = parse_hwinfo(&mem).unwrap();
        assert_eq!(
            (r.cpu_temp, r.gpu_temp, r.cpu_load, r.gpu_load),
            (Some(56.2), Some(61.8), Some(38.0), Some(84.0))
        );
        assert_eq!((r.ram_load, r.fps.map(|f| f.round())), (Some(57.0), Some(144.0)));
        assert!((r.ram_used_gb.unwrap() - 17.137).abs() < 0.01, "{:?}", r.ram_used_gb);
        mem[0..4].copy_from_slice(b"DEAD");
        assert_eq!(parse_hwinfo(&mem), None, "HWiNFO stopped publishing");
        // A count beyond the buffer is not read past its end.
        mem[0..4].copy_from_slice(b"HWiS");
        put(&mut mem, 40, 1_000_000);
        assert!(parse_hwinfo(&mem).is_some());
    }

    #[test]
    fn hwinfo_prefers_the_package_temperature_whatever_the_order() {
        assert!(cpu_temp_rank("CPU Package") < cpu_temp_rank("Core Max"));
        assert!(cpu_temp_rank("Core Max") < cpu_temp_rank("CPU"));
        assert_eq!(cpu_temp_rank("GPU Temperature"), None);
        assert_eq!(cpu_temp_rank("CPU Package Power"), None);
    }

    fn mahm_memory(rows: &[(&str, &str, f32)]) -> Vec<u8> {
        let (head, size) = (32usize, 1324usize);
        let mut mem = vec![0u8; head + size * rows.len()];
        mem[0..4].copy_from_slice(b"MHAM");
        put(&mut mem, 4, 0x0002_0000);
        put(&mut mem, 8, head as u32);
        put(&mut mem, 12, rows.len() as u32);
        put(&mut mem, 16, size as u32);
        for (i, (name, units, value)) in rows.iter().enumerate() {
            let b = head + i * size;
            mem[b..b + name.len()].copy_from_slice(name.as_bytes());
            mem[b + 260..b + 260 + units.len()].copy_from_slice(units.as_bytes());
            mem[b + 1300..b + 1304].copy_from_slice(&value.to_le_bytes());
        }
        mem
    }

    #[test]
    fn afterburner_readings_are_found_by_name() {
        let mem = mahm_memory(&[
            ("GPU temperature", "C", 61.0),
            ("CPU1 temperature", "C", 58.0),
            ("CPU2 temperature", "C", 63.0),
            ("CPU temperature", "C", 55.0),
            ("CPU usage", "%", 37.0),
            ("Framerate", "FPS", 144.0),
            ("GPU usage", "%", f32::MAX),
        ]);
        assert_eq!(mahm_extent(&mem[..64]), Some(mem.len()));
        let r = parse_mahm(&mem).unwrap();
        assert_eq!((r.cpu_temp, r.gpu_temp, r.cpu_load, r.fps), (Some(55.0), Some(61.0), Some(37.0), Some(144.0)));
        assert_eq!(r.gpu_load, None, "FLT_MAX means no data");
        // Without a package value the hottest core counts; Fahrenheit is converted.
        let mem = mahm_memory(&[("CPU1 temperature", "F", 140.0), ("CPU2 temperature", "F", 149.0)]);
        assert_eq!(parse_mahm(&mem).unwrap().cpu_temp, Some(65.0));
        let mut dead = mem.clone();
        dead[0..4].copy_from_slice(&0xDEADu32.to_le_bytes());
        assert_eq!(parse_mahm(&dead), None);
        assert_eq!(mahm_extent(&dead), None);
        // A count beyond the copy is not read past its end.
        let mut short = mahm_memory(&[("CPU temperature", "C", 50.0)]);
        put(&mut short, 12, 900);
        assert_eq!(parse_mahm(&short).unwrap().cpu_temp, Some(50.0));
    }

    #[test]
    fn core_temp_gives_the_hottest_core() {
        let mut mem = vec![0u8; 3200];
        put(&mut mem, coretemp::OFF_CORE_COUNT, 4);
        put(&mut mem, coretemp::OFF_CPU_COUNT, 1);
        put(&mut mem, coretemp::OFF_TJMAX, 100);
        for (i, t) in [48.0f32, 61.0, 55.0, 52.0].iter().enumerate() {
            let b = coretemp::OFF_TEMP + 4 * i;
            mem[b..b + 4].copy_from_slice(&t.to_le_bytes());
        }
        assert_eq!(parse_coretemp(&mem).unwrap().cpu_temp, Some(61.0));
        // "Distance to TjMax": 100 - 39 = 61.
        mem[coretemp::OFF_DELTA] = 1;
        for (i, t) in [52.0f32, 39.0, 45.0, 48.0].iter().enumerate() {
            let b = coretemp::OFF_TEMP + 4 * i;
            mem[b..b + 4].copy_from_slice(&t.to_le_bytes());
        }
        assert_eq!(parse_coretemp(&mem).unwrap().cpu_temp, Some(61.0));
        mem[coretemp::OFF_DELTA] = 0;
        mem[coretemp::OFF_FAHRENHEIT] = 1;
        for (i, t) in [140.0f32, 149.0, 0.0, 0.0].iter().enumerate() {
            let b = coretemp::OFF_TEMP + 4 * i;
            mem[b..b + 4].copy_from_slice(&t.to_le_bytes());
        }
        assert_eq!(parse_coretemp(&mem).unwrap().cpu_temp, Some(65.0));
        // Absurd counts read only what is there; nothing valid is no reading.
        put(&mut mem, coretemp::OFF_CORE_COUNT, u32::MAX);
        put(&mut mem, coretemp::OFF_CPU_COUNT, u32::MAX);
        parse_coretemp(&mem);
        assert_eq!(parse_coretemp(&vec![0u8; 3200]), None);
        assert_eq!(parse_coretemp(&mem[..100]), None);
    }

    #[test]
    fn aida64_ids_are_mapped() {
        let text = "<sys><id>SCPUUTI</id><label>CPU Utilization</label><value>12</value></sys>\
                    <temp><id>TCPUPKG</id><label>CPU Package</label><value>55,5</value></temp>\
                    <temp><id>TGPU1</id><label>GPU</label><value>62</value></temp>\
                    <sys><id>SGPU1UTI</id><label>GPU1 Utilization</label><value>84</value></sys>\
                    <sys><id>SUSEDMEM</id><label>Used Memory</label><value>17548</value></sys>\
                    <sys><id>SMEMUTI</id><label>Memory Utilization</label><value>57</value></sys>\
                    <sys><id>SRTSSFPS</id><label>RTSS FPS</label><value>144</value></sys>";
        let r = parse_aida64(text).unwrap();
        assert_eq!(
            (r.cpu_load, r.cpu_temp, r.gpu_temp, r.gpu_load, r.ram_load, r.fps),
            (Some(12.0), Some(55.5), Some(62.0), Some(84.0), Some(57.0), Some(144.0))
        );
        assert_eq!(parse_aida64("nothing here"), None);
        assert_eq!(
            parse_aida64("<id>TCPU</id><value>9999</value>").unwrap().cpu_temp,
            None,
            "implausible"
        );
    }

    #[test]
    fn lhm_tree_is_searched() {
        let json = serde_json::json!({"Text": "Sensor", "Children": [{"Text": "PC", "Children": [
            {"Text": "AMD Ryzen 7", "Children": [
                {"Text": "Temperatures", "Children": [
                    {"Text": "Core (Tctl/Tdie)", "SensorId": "/amdcpu/0/temperature/2", "Type": "Temperature", "Value": "56,0 °C"}]},
                {"Text": "Load", "Children": [
                    {"Text": "CPU Total", "SensorId": "/amdcpu/0/load/0", "Type": "Load", "Value": "38.0 %"}]}]},
            {"Text": "NVIDIA GeForce", "Children": [
                {"Text": "GPU Core", "SensorId": "/gpu-nvidia/0/temperature/0", "Type": "Temperature", "Value": "62.0 °C"},
                {"Text": "GPU Core", "SensorId": "/gpu-nvidia/0/load/0", "Type": "Load", "Value": "84.0 %"}]},
            {"Text": "Memory", "Children": [
                {"Text": "Memory", "SensorId": "/ram/load/0", "Type": "Load", "Value": "57.0 %"},
                {"Text": "Memory Used", "SensorId": "/ram/data/0", "Type": "Data", "Value": "17.1 GB"}]}]}]});
        let r = parse_lhm(&json).unwrap();
        assert_eq!(
            (r.cpu_temp, r.cpu_load, r.gpu_temp, r.gpu_load, r.ram_load),
            (Some(56.0), Some(38.0), Some(62.0), Some(84.0), Some(57.0))
        );
        assert!((r.ram_used_gb.unwrap() - 17.1).abs() < 0.01);
        assert_eq!(parse_lhm(&serde_json::json!({"Text": "empty"})), None);
    }

    #[test]
    fn open_hardware_monitor_tree_without_sensor_ids() {
        // OpenHardwareMonitor 0.9: no SensorId / Type; hardware from the icon, kind from the group.
        let leaf = |t: &str, v: &str| serde_json::json!({"Text": t, "Value": v, "Children": [], "ImageURL": ""});
        let group = |t: &str, icon: &str, c: Vec<serde_json::Value>| {
            serde_json::json!({"Text": t, "Value": "", "ImageURL": icon, "Children": c})
        };
        let json = serde_json::json!({"Text": "Sensor", "Value": "", "Children": [{"Text": "PC", "Value": "", "ImageURL": "images_icon/computer.png", "Children": [
            group("Intel Core i7", "images_icon/cpu.png", vec![
                group("Temperatures", "images_icon/temperature.png", vec![leaf("CPU Core #1", "48.0 °C"), leaf("CPU Package", "52.0 °C")]),
                group("Load", "images_icon/load.png", vec![leaf("CPU Total", "17.5 %")]),
            ]),
            group("Generic Memory", "images_icon/ram.png", vec![
                group("Load", "images_icon/load.png", vec![leaf("Memory", "41.0 %")]),
                group("Data", "images_icon/data.png", vec![leaf("Used Memory", "6.5 GB")]),
            ]),
            group("NVIDIA GeForce", "images_icon/nvidia.png", vec![
                group("Temperatures", "images_icon/temperature.png", vec![leaf("GPU Core", "60.0 °C")]),
            ]),
            group("Samsung SSD", "images_icon/hdd.png", vec![
                group("Temperatures", "images_icon/temperature.png", vec![leaf("Temperature", "99.0 °C")]),
            ]),
        ]}]});
        let r = parse_lhm(&json).unwrap();
        assert_eq!(r.cpu_temp, Some(52.0), "the package, not the first core");
        assert_eq!(r.cpu_load, Some(17.5));
        assert_eq!(r.gpu_temp, Some(60.0));
        assert_eq!(r.ram_load, Some(41.0));
        assert_eq!(r.ram_used_gb, Some(6.5), "LHM / OHM GB are already GiB");
    }

    #[test]
    fn only_a_200_response_has_a_body() {
        let ok = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{}";
        assert_eq!(http_ok_body(ok), Some(&b"{}"[..]));
        let not_found = b"HTTP/1.1 404 Not Found\r\nContent-Length: 2000\r\n\r\n{}";
        assert_eq!(http_ok_body(not_found), None, "' 200' in a header is not the status");
        assert_eq!(http_ok_body(b"HTTP/1.0 2000 X\r\n\r\n{}"), None);
        assert_eq!(http_ok_body(b"SSH-2.0 200\r\n\r\n"), None);
        assert_eq!(http_ok_body(b"HTTP/1.1 200 OK"), None, "no line end");
    }

    #[test]
    fn cpu_load_and_combination() {
        let a = CpuTimes {
            idle: 100,
            kernel: 200,
            user: 100,
        };
        let b = CpuTimes {
            idle: 160,
            kernel: 260,
            user: 140,
        };
        assert_eq!(cpu_load(a, b), Some(40.0));
        assert_eq!(cpu_load(b, a), None, "times never run backwards");
        let native = Readings {
            cpu_load: Some(40.0),
            ..Readings::default()
        };
        let hw = Readings {
            cpu_load: Some(99.0),
            cpu_temp: Some(55.0),
            ..Readings::default()
        };
        let mut hist = (Vec::new(), Vec::new());
        let s = combine(&native, &[hw], Some(32.0), true, &mut hist);
        assert_eq!(
            (s.cpu_load, s.cpu_temp, s.ram_total_gb),
            (Some(40.0), Some(55.0), Some(32.0)),
            "GxOled's own load wins"
        );
        for _ in 0..200 {
            combine(&native, &[], None, false, &mut hist);
        }
        assert_eq!(hist.0.len(), HISTORY);
    }

    #[test]
    fn adl_reads_the_dedicated_radeon() {
        // As the driver of a Ryzen 9 7900X + RX 9070 XT PC lists them: the CPU's integrated GPU first, then the card,
        // each GPU once per display output.
        let igpu = |index| AdlAdapter {
            index,
            present: true,
            discrete: false,
        };
        let card = |index| AdlAdapter {
            index,
            present: true,
            discrete: true,
        };
        assert_eq!(adl_pick(&[igpu(0), igpu(1), card(5), card(6)]), Some(5));
        assert_eq!(adl_pick(&[igpu(0), igpu(1)]), Some(0), "an APU without a graphics card");
        let gone = AdlAdapter {
            present: false,
            ..card(2)
        };
        assert_eq!(adl_pick(&[gone]), None);
        assert_eq!(adl_pick(&[]), None);
    }

    #[test]
    fn adl_temperature_is_the_edge_sensor() {
        let mut log = [[0i32; 2]; 256];
        assert_eq!(adl_gpu_temp(&log), None, "no sensor supported");
        // Values read on an RX 9070 XT: edge 48 °C, memory 52 °C, hotspot 49 °C.
        log[8] = [1, 48];
        log[9] = [1, 52];
        log[27] = [1, 49];
        assert_eq!(adl_gpu_temp(&log), Some(48.0), "the edge, as AMD's software shows it");
        // The integrated GPU of a Ryzen 7900X has no edge sensor, only its graphics block's temperature.
        let mut apu = [[0i32; 2]; 256];
        apu[28] = [1, 44];
        apu[29] = [1, 49];
        assert_eq!(adl_gpu_temp(&apu), Some(44.0));
        log[8] = [0, 48];
        assert_eq!(adl_gpu_temp(&log), None, "an unsupported sensor is not read");
        log[8] = [1, 0];
        assert_eq!(adl_gpu_temp(&log), None, "0 °C is a missing reading");
        assert_eq!(adl_gpu_temp(&log[..5]), None, "short");
    }
}

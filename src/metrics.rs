use crate::core::Config;
use nanoserde::{DeJson, SerJson};
use std::{
    mem::{size_of, zeroed},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    NetworkManagement::IpHelper::*,
    Storage::FileSystem::*,
    System::IO::DeviceIoControl,
    System::{LibraryLoader::*, Power::*, SystemInformation::*, Threading::GetSystemTimes},
};
use winreg::{enums::*, RegKey};
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn ft(f: FILETIME) -> u64 {
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}
fn cpu_times() -> Option<(u64, u64)> {
    unsafe {
        let (mut i, mut k, mut u) = (zeroed(), zeroed(), zeroed());
        if GetSystemTimes(&mut i, &mut k, &mut u) == 0 {
            None
        } else {
            Some((ft(i), ft(k) + ft(u)))
        }
    }
}
fn cpu_load(a: Option<(u64, u64)>, b: Option<(u64, u64)>) -> Option<f32> {
    let (a, b) = (a?, b?);
    let total = b.1.checked_sub(a.1)?;
    let idle = b.0.checked_sub(a.0)?;
    if total == 0 {
        return None;
    }
    Some((100.0 * (1. - idle as f64 / total as f64)).clamp(0., 100.) as f32)
}
fn memory() -> Option<(f32, f32)> {
    unsafe {
        let mut m: MEMORYSTATUSEX = zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) == 0 {
            return None;
        }
        Some((
            (m.ullTotalPhys - m.ullAvailPhys) as f32 / 1073741824.,
            m.ullTotalPhys as f32 / 1073741824.,
        ))
    }
}
fn disk(d: &str) -> Option<(f32, f32)> {
    unsafe {
        let (mut a, mut t, mut f) = (0, 0, 0);
        if GetDiskFreeSpaceExW(wide(d).as_ptr(), &mut a, &mut t, &mut f) == 0 || t == 0 {
            None
        } else {
            Some(((t - f) as f32 / 1073741824., t as f32 / 1073741824.))
        }
    }
}
fn net() -> Option<(u64, u64)> {
    unsafe {
        let mut p: *mut MIB_IF_TABLE2 = null_mut();
        if GetIfTable2(&mut p) != 0 || p.is_null() {
            return None;
        }
        let n = (*p).NumEntries.min(4096) as usize;
        let arr = std::slice::from_raw_parts((*p).Table.as_ptr(), n);
        let mut sums = (0u64, 0u64);
        for x in arr {
            if x.OperStatus == 1 && matches!(x.Type, 6 | 71) {
                sums.0 = sums.0.saturating_add(x.InOctets);
                sums.1 = sums.1.saturating_add(x.OutOctets);
            }
        }
        FreeMibTable(p.cast());
        Some(sums)
    }
}
fn net_delta(a: Option<(u64, u64)>, b: Option<(u64, u64)>, sec: f64) -> Option<(f32, f32)> {
    let (a, b) = (a?, b?);
    if sec <= 0.01 {
        return None;
    }
    Some((
        (b.0.checked_sub(a.0)? as f64 / sec / 1024.) as f32,
        (b.1.checked_sub(a.1)? as f64 / sec / 1024.) as f32,
    ))
}
pub fn clock(seconds: bool) -> (String, String) {
    unsafe {
        let mut t: SYSTEMTIME = zeroed();
        GetLocalTime(&mut t);
        (
            if seconds {
                format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
            } else {
                format!("{:02}:{:02}", t.wHour, t.wMinute)
            },
            format!("{:02}.{:02}.{:04}", t.wDay, t.wMonth, t.wYear),
        )
    }
}
fn cpu_name() -> String {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0")
        .ok()
        .and_then(|k| k.get_value::<String, _>("ProcessorNameString").ok())
        .map(|s| s.trim().into())
        .unwrap_or("CPU".into())
}
fn nominal_mhz() -> Option<f32> {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("~MHz").ok())
        .map(|x| x as f32)
}
#[derive(Clone, Debug, Default, SerJson, DeJson)]
#[nserde(default)]
pub struct DriveTemp {
    pub index: u32,
    pub name: String,
    pub primary: Option<f32>,
    pub other_max: Option<f32>,
}
#[derive(Clone, Debug, Default, SerJson, DeJson)]
#[nserde(default)]
pub struct Metrics {
    pub battery: Option<f32>,
    pub ac: Option<bool>,
    pub charging: Option<bool>,
    pub battery_minutes: Option<u32>,
    pub cpu_fan: Option<f32>,
    pub board_temp: Option<f32>,
    pub storage_temp: Option<f32>,
    pub storage_name: String,
    pub storage_other_max: Option<f32>,
    pub drive_temps: Vec<DriveTemp>,
    pub lhm_storage_raw: Option<f32>,
    pub cores: u32,
    pub cpu_name: String,
    pub gpu_name: String,
    pub cpu: Option<f32>,
    pub cpu_windows: Option<f32>,
    pub cpu_mhz_windows: Option<f32>,
    pub cpu_temp: Option<f32>,
    pub shared_cpu_stamp: Option<u64>,
    pub cpu_mhz: Option<f32>,
    pub cpu_power: Option<f32>,
    pub cpu_mhz_nominal: Option<f32>,
    pub gpu: Option<f32>,
    pub gpu_temp: Option<f32>,
    pub gpu_mhz: Option<f32>,
    pub gpu_power: Option<f32>,
    pub gpu_fan: Option<f32>,
    pub gpu_fan_percent: Vec<Option<f32>>,
    pub gpu_fan_rpm: Vec<Option<f32>>,
    pub ram: Option<(f32, f32)>,
    pub ram_mts: Option<f32>,
    pub vram: Option<(f32, f32)>,
    pub net: Option<(f32, f32)>,
    pub disk_c: Option<(f32, f32)>,
    pub disk_p: Option<(f32, f32)>,
    pub uptime_min: u64,
    pub weather_temp: Option<f32>,
    pub weather_wind: Option<f32>,
    pub weather_direction: Option<f32>,
    pub weather_code: Option<i32>,
    pub sensor_status: String,
    pub demo: bool,
    pub media: Vec<crate::media::Session>,
}
impl Metrics {
    pub fn demo() -> Self {
        Self {
            battery: Some(73.),
            ac: Some(true),
            charging: Some(true),
            battery_minutes: Some(100),
            cpu_fan: Some(1200.),
            board_temp: Some(43.),
            storage_temp: Some(48.),
            storage_name: "Example SSD".into(),
            storage_other_max: Some(55.),
            drive_temps: vec![DriveTemp {
                index: 0,
                name: "Example SSD".into(),
                primary: Some(48.),
                other_max: Some(55.),
            }],
            lhm_storage_raw: None,
            cores: 12,
            cpu_name: "Ryzen 7 • sample".into(),
            gpu_name: "GeForce RTX • sample".into(),
            cpu: Some(37.),
            cpu_windows: Some(34.),
            cpu_mhz_windows: Some(4560.),
            cpu_temp: Some(58.),
            shared_cpu_stamp: None,
            cpu_mhz: Some(4880.),
            cpu_power: Some(51.),
            cpu_mhz_nominal: Some(3800.),
            gpu: Some(64.),
            gpu_temp: Some(66.),
            gpu_mhz: Some(2640.),
            gpu_power: Some(117.),
            gpu_fan: Some(46.),
            gpu_fan_percent: vec![Some(46.), Some(45.), Some(43.)],
            gpu_fan_rpm: vec![Some(1500.), Some(1460.), Some(1430.)],
            ram: Some((25.8, 64.)),
            ram_mts: Some(6000.),
            vram: Some((7.2, 16.)),
            net: Some((1380., 184.)),
            disk_c: Some((1230., 1863.)),
            disk_p: Some((89., 223.)),
            uptime_min: 367,
            weather_temp: Some(-7.),
            weather_wind: Some(2.4),
            weather_direction: Some(45.),
            weather_code: Some(73),
            sensor_status: "SIMULATED / ДЕМО".into(),
            demo: true,
            media: vec![],
        }
    }
}
#[repr(C)]
struct NvFanSpeed {
    version: u32,
    fan: u32,
    speed: u32,
}
#[repr(C)]
struct NvUtil {
    gpu: u32,
    memory: u32,
}
#[repr(C)]
struct NvMemory {
    total: u64,
    free: u64,
    used: u64,
}
// NVIDIA NVML device framebuffer memory, NOT host RAM or shared system memory.
fn dedicated_vram_gib(used: u64, total: u64) -> Option<(f32, f32)> {
    if total == 0 || used > total {
        return None;
    }
    const GIB: f64 = 1_073_741_824.0;
    Some(((used as f64 / GIB) as f32, (total as f64 / GIB) as f32))
}
type NvDevice = *mut core::ffi::c_void;
struct Nvml {
    lib: HMODULE,
    device: NvDevice,
}
impl Nvml {
    unsafe fn get<T: Copy>(&self, name: &[u8]) -> Option<T> {
        let p = GetProcAddress(self.lib, name.as_ptr())?;
        Some(std::mem::transmute_copy(&p))
    }
    fn load() -> Option<Self> {
        unsafe {
            let system = std::env::var("WINDIR").unwrap_or("C:\\Windows".into());
            let paths = [
                PathBuf::from(system).join("System32/nvml.dll"),
                PathBuf::from("C:\\Program Files\\NVIDIA Corporation\\NVSMI\\nvml.dll"),
            ];
            let p = paths.iter().find(|p| p.exists())?;
            let l = LoadLibraryW(wide(&p.to_string_lossy()).as_ptr());
            if l.is_null() {
                return None;
            }
            let mut x = Self {
                lib: l,
                device: null_mut(),
            };
            let init: unsafe extern "C" fn() -> i32 = x.get(b"nvmlInit_v2\0")?;
            let get: unsafe extern "C" fn(u32, *mut NvDevice) -> i32 =
                x.get(b"nvmlDeviceGetHandleByIndex_v2\0")?;
            if init() != 0 || get(0, &mut x.device) != 0 {
                return None;
            }
            Some(x)
        }
    }
    fn read_vram(&self) -> Option<(f32, f32)> {
        unsafe {
            let get = self.get::<unsafe extern "C" fn(NvDevice, *mut NvMemory) -> i32>(
                b"nvmlDeviceGetMemoryInfo\0",
            )?;
            let mut v: NvMemory = zeroed();
            if get(self.device, &mut v) != 0 {
                return None;
            }
            dedicated_vram_gib(v.used, v.total)
        }
    }
    fn update(&self, m: &mut Metrics) {
        unsafe {
            if let Some(f) = self.get::<unsafe extern "C" fn(NvDevice, *mut NvUtil) -> i32>(
                b"nvmlDeviceGetUtilizationRates\0",
            ) {
                let mut u: NvUtil = zeroed();
                m.gpu = (f(self.device, &mut u) == 0).then_some(u.gpu as f32);
            }
            // Clear stale readings on a missing symbol, NVML error, or invalid totals.
            m.vram = self.read_vram();
            if let Some(f) = self.get::<unsafe extern "C" fn(NvDevice, u32, *mut u32) -> i32>(
                b"nvmlDeviceGetTemperature\0",
            ) {
                let mut v = 0;
                m.gpu_temp = (f(self.device, 0, &mut v) == 0).then_some(v as f32)
            }
            if let Some(f) = self.get::<unsafe extern "C" fn(NvDevice, u32, *mut u32) -> i32>(
                b"nvmlDeviceGetClockInfo\0",
            ) {
                let mut v = 0;
                m.gpu_mhz = (f(self.device, 0, &mut v) == 0).then_some(v as f32)
            }
            if let Some(f) = self.get::<unsafe extern "C" fn(NvDevice, *mut u32) -> i32>(
                b"nvmlDeviceGetPowerUsage\0",
            ) {
                let mut v = 0;
                m.gpu_power = (f(self.device, &mut v) == 0).then_some(v as f32 / 1000.)
            }
            if let Some(f) = self
                .get::<unsafe extern "C" fn(NvDevice, *mut u32) -> i32>(b"nvmlDeviceGetFanSpeed\0")
            {
                let mut v = 0;
                m.gpu_fan = (f(self.device, &mut v) == 0).then_some(v as f32)
            }
            m.gpu_fan_percent.clear();
            m.gpu_fan_rpm.clear();
            if let Some(count) = self
                .get::<unsafe extern "C" fn(NvDevice, *mut u32) -> i32>(b"nvmlDeviceGetNumFans\0")
            {
                let mut n = 0;
                if count(self.device, &mut n) == 0 {
                    for fan in 0..n.min(8) {
                        let mut percent = 0u32;
                        let p = self
                            .get::<unsafe extern "C" fn(NvDevice, u32, *mut u32) -> i32>(
                                b"nvmlDeviceGetFanSpeed_v2\0",
                            )
                            .and_then(|f| {
                                (f(self.device, fan, &mut percent) == 0).then_some(percent as f32)
                            });
                        let mut info = NvFanSpeed {
                            version: (size_of::<NvFanSpeed>() as u32) | (1 << 24),
                            fan,
                            speed: 0,
                        };
                        let rpm = self
                            .get::<unsafe extern "C" fn(NvDevice, *mut NvFanSpeed) -> i32>(
                                b"nvmlDeviceGetFanSpeedRPM\0",
                            )
                            .and_then(|f| {
                                (f(self.device, &mut info) == 0).then_some(info.speed as f32)
                            });
                        m.gpu_fan_percent.push(p);
                        m.gpu_fan_rpm.push(rpm);
                    }
                }
            }
            if m.gpu_name.is_empty() {
                if let Some(f) = self.get::<unsafe extern "C" fn(NvDevice, *mut u8, u32) -> i32>(
                    b"nvmlDeviceGetName\0",
                ) {
                    let mut b = [0u8; 96];
                    if f(self.device, b.as_mut_ptr(), 96) == 0 {
                        m.gpu_name = String::from_utf8_lossy(
                            &b[..b.iter().position(|v| *v == 0).unwrap_or(96)],
                        )
                        .into();
                    }
                }
            }
        }
    }
}
impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe {
            if let Some(f) = self.get::<unsafe extern "C" fn() -> i32>(b"nvmlShutdown\0") {
                let _ = f();
            }
            FreeLibrary(self.lib);
        }
    }
}
/// A one-shot, read-only dedicated VRAM diagnostic; does not launch a CPU provider.
pub fn snapshot_gpu_vram() -> Option<(f32, f32)> {
    Nvml::load().and_then(|nv| nv.read_vram())
}
#[cfg(test)]
mod dedicated_vram_tests {
    use super::*;

    #[test]
    fn byte_units_and_invalid_nvml_samples() {
        let gib = 1_073_741_824;
        assert_eq!(dedicated_vram_gib(2 * gib, 16 * gib), Some((2.0, 16.0)));
        assert_eq!(dedicated_vram_gib(0, 16 * gib), Some((0.0, 16.0)));
        assert_eq!(dedicated_vram_gib(0, 0), None);
        assert_eq!(dedicated_vram_gib(17 * gib, 16 * gib), None);
    }
}
fn hidden(program: &str) -> Command {
    let mut c = Command::new(program);
    c.creation_flags(0x08000000).stdin(Stdio::null());
    c
}
#[derive(DeJson)]
struct WeatherResp {
    current: Option<WeatherCurrent>,
}
#[derive(DeJson)]
struct WeatherCurrent {
    temperature_2m: Option<f32>,
    wind_speed_10m: Option<f32>,
    wind_direction_10m: Option<f32>,
    weather_code: Option<i32>,
}
#[derive(DeJson)]
struct GeoResp {
    results: Option<Vec<GeoResult>>,
}
#[derive(DeJson)]
struct GeoResult {
    name: String,
    latitude: f64,
    longitude: f64,
    country: Option<String>,
}
fn curl(args: &[&str]) -> Option<String> {
    let w = std::env::var("WINDIR").unwrap_or("C:\\Windows".into());
    let p = PathBuf::from(w).join("System32/curl.exe");
    let out = hidden(p.to_str()?)
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--max-time",
            "8",
            "--max-filesize",
            "262144",
        ])
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into())
}
pub fn geocode(q: &str, russian: bool) -> Result<(String, f64, f64), String> {
    let name = format!("name={}", q.trim());
    let s = curl(&[
        "--get",
        "https://geocoding-api.open-meteo.com/v1/search",
        "--data-urlencode",
        &name,
        "--data",
        "count=1",
        "--data",
        if russian {
            "language=ru"
        } else {
            "language=en"
        },
    ])
    .ok_or("Weather network unavailable")?;
    let mut r = GeoResp::deserialize_json(&s)
        .map_err(|_| "Invalid response")?
        .results
        .ok_or("City not found")?;
    let a = r.pop().ok_or("City not found")?;
    if !(a.latitude.abs() <= 90. && a.longitude.abs() <= 180.) {
        return Err("Invalid coordinates".into());
    }
    Ok((
        format!(
            "{}{}",
            a.name,
            a.country.map(|v| format!(", {v}")).unwrap_or_default()
        ),
        a.latitude,
        a.longitude,
    ))
}
fn weather(lat: f64, lon: f64) -> Option<WeatherCurrent> {
    let url=format!("https://api.open-meteo.com/v1/forecast?latitude={lat:.5}&longitude={lon:.5}&current=temperature_2m,wind_speed_10m,wind_direction_10m,weather_code&wind_speed_unit=ms");
    WeatherResp::deserialize_json(&curl(&[&url])?).ok()?.current
}
pub fn start(config: Arc<Mutex<Config>>, shared: Arc<Mutex<Metrics>>, stop: Arc<AtomicBool>) {
    let st = stop.clone();
    let mm = shared.clone();
    thread::spawn(move || {
        let nv = Nvml::load();
        let mut prev_cpu = cpu_times();
        let mut prev_net = net();
        let mut tick = Instant::now();
        let cn = cpu_name();
        let nominal = nominal_mhz();
        let ram_mts = memory_rate();
        let pdh = WindowsCpu::open();
        let mut drive_tick = Instant::now() - Duration::from_secs(31);
        while !st.load(Ordering::Relaxed) {
            let now = Instant::now();
            let c = cpu_times();
            let n = net();
            let elapsed = now.duration_since(tick).as_secs_f64();
            let (cpu, mem, nt, dc, dp) = (
                cpu_load(prev_cpu, c),
                memory(),
                net_delta(prev_net, n, elapsed),
                disk("C:\\"),
                disk("P:\\"),
            );
            prev_cpu = c;
            prev_net = n;
            tick = now;
            let win = pdh.as_ref().map(|q| q.sample()).unwrap_or_default();
            let drive_read = if drive_tick.elapsed() > Duration::from_secs(30) {
                drive_tick = Instant::now();
                Some(native_drive_temps())
            } else {
                None
            };
            if let Ok(mut m) = mm.lock() {
                if let Some(v) = drive_read {
                    update_drives(&mut m, v)
                }
                m.cpu_name = cn.clone();
                update_battery(&mut m);
                if cpu.is_some() {
                    m.cpu = cpu;
                }
                m.cpu_windows = win.load.or(cpu).or(m.cpu);
                m.cpu_mhz_windows = estimate_windows_mhz(win.base, nominal, win.performance);
                apply_shared_cpu(&mut m, shared_cpu());
                m.cpu_mhz_nominal = nominal;
                m.ram = mem;
                m.ram_mts = ram_mts;
                m.net = nt;
                m.disk_c = dc;
                m.disk_p = dp;
                m.uptime_min = unsafe { GetTickCount64() / 60000 };
                if let Some(nv) = &nv {
                    nv.update(&mut m);
                }
            }
            thread::sleep(Duration::from_millis(800));
        }
    });
    {
        let st = stop.clone();
        let mm = shared.clone();
        let cfg = config.clone();
        thread::spawn(move || {
            let mut last = Instant::now() - Duration::from_secs(8);
            while !st.load(Ordering::Relaxed) {
                let on = {
                    let c = cfg.lock().unwrap();
                    c.widgets.contains(&49)
                        || c.pages_config
                            .iter()
                            .any(|p| p.cards_layout.iter().any(|l| l.widget == 49))
                };
                if on && last.elapsed() >= Duration::from_secs(4) {
                    last = Instant::now();
                    let items = crate::media::sessions();
                    if let Ok(mut m) = mm.lock() {
                        m.media = items;
                    }
                } else if !on {
                    if let Ok(mut m) = mm.lock() {
                        m.media.clear();
                    }
                }
                thread::sleep(Duration::from_millis(500));
            }
        });
    }
    thread::spawn(move || {
        let mut last = None;
        let mut instant = Instant::now() - Duration::from_secs(601);
        while !stop.load(Ordering::Relaxed) {
            let c = config.lock().unwrap().clone();
            let key = (c.weather, c.lat.to_bits(), c.lon.to_bits());
            if last != Some(key) || instant.elapsed().as_secs() > 600 {
                last = Some(key);
                instant = Instant::now();
                let d = if c.weather {
                    weather(c.lat, c.lon)
                } else {
                    None
                };
                if let Ok(mut m) = shared.lock() {
                    m.weather_temp = d.as_ref().and_then(|x| x.temperature_2m);
                    m.weather_wind = d.as_ref().and_then(|x| x.wind_speed_10m);
                    m.weather_direction = d.as_ref().and_then(|x| x.wind_direction_10m);
                    m.weather_code = d.and_then(|x| x.weather_code)
                }
            }
            thread::sleep(Duration::from_millis(500));
        }
    });
}
pub fn snapshot_basic() -> Metrics {
    let a = cpu_times();
    let n = net();
    thread::sleep(Duration::from_millis(300));
    let b = cpu_times();
    let mut m = Metrics {
        cpu_name: cpu_name(),
        cpu: cpu_load(a, b),
        cpu_mhz_nominal: nominal_mhz(),
        ram: memory(),
        ram_mts: memory_rate(),
        disk_c: disk("C:\\"),
        disk_p: disk("P:\\"),
        net: net_delta(n, net(), 0.3),
        uptime_min: unsafe { GetTickCount64() / 60000 },
        sensor_status: "Basic native metrics".into(),
        ..Metrics::default()
    };
    update_battery(&mut m);
    apply_shared_cpu(&mut m, shared_cpu());
    update_drives(&mut m, native_drive_temps());
    if let Some(n) = Nvml::load() {
        n.update(&mut m)
    }
    m
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deltas() {
        assert_eq!(cpu_load(Some((10, 20)), Some((20, 40))), Some(50.));
        assert!(cpu_load(Some((10, 20)), Some((9, 40))).is_none());
        assert_eq!(
            net_delta(Some((100, 100)), Some((1124, 2148)), 1.),
            Some((1., 2.))
        );
    }
    #[test]
    fn real_basic() {
        let s = snapshot_basic();
        assert!(s.ram.is_some());
        assert!(s.cpu.is_some());
        assert!(s.disk_c.is_some());
        assert!(!s.cpu_name.is_empty());
    }
}

fn update_battery(m: &mut Metrics) {
    unsafe {
        let mut p: SYSTEM_POWER_STATUS = zeroed();
        if GetSystemPowerStatus(&mut p) != 0 {
            m.ac = match p.ACLineStatus {
                0 => Some(false),
                1 => Some(true),
                _ => None,
            };
            let present = p.BatteryFlag != 255 && p.BatteryFlag & 128 == 0;
            if present {
                m.battery = (p.BatteryLifePercent <= 100).then_some(p.BatteryLifePercent as f32);
                m.charging = Some(p.BatteryFlag & 8 != 0);
                m.battery_minutes =
                    (p.BatteryLifeTime != u32::MAX).then_some(p.BatteryLifeTime / 60);
            } else {
                m.battery = None;
                m.charging = None;
                m.battery_minutes = None;
            }
        }
        let mut si: SYSTEM_INFO = zeroed();
        GetSystemInfo(&mut si);
        m.cores = si.dwNumberOfProcessors;
    }
}
// Microsoft IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_TEMPERATURE_DATA_DESCRIPTOR.
// Open handles with desired access 0; never issue a write/control or threshold command.
fn native_drive_temps() -> Vec<DriveTemp> {
    unsafe {
        fn query(h: HANDLE, property: u32) -> Option<Vec<u8>> {
            unsafe {
                let mut input = [0u8; 12];
                input[..4].copy_from_slice(&property.to_le_bytes());
                let mut output = vec![0u8; 4096];
                let mut bytes = 0u32;
                if DeviceIoControl(
                    h,
                    0x2d1400,
                    input.as_ptr().cast(),
                    input.len() as u32,
                    output.as_mut_ptr().cast(),
                    output.len() as u32,
                    &mut bytes,
                    null_mut(),
                ) == 0
                {
                    return None;
                }
                output.truncate(bytes as usize);
                Some(output)
            }
        }
        fn u32at(v: &[u8], i: usize) -> Option<usize> {
            Some(u32::from_le_bytes(v.get(i..i + 4)?.try_into().ok()?) as usize)
        }
        fn cstr(v: &[u8], i: usize) -> String {
            if i == 0 || i >= v.len() {
                return String::new();
            }
            let b = &v[i..];
            String::from_utf8_lossy(&b[..b.iter().position(|x| *x == 0).unwrap_or(b.len()).min(80)])
                .trim()
                .to_owned()
        }
        let mut drives = vec![];
        for index in 0..16u32 {
            let path = wide(&format!(r"\\.\PhysicalDrive{index}"));
            let h = CreateFileW(
                path.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null_mut(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                null_mut(),
            );
            if h == INVALID_HANDLE_VALUE {
                continue;
            }
            let desc = query(h, 0);
            let name = desc
                .as_ref()
                .map(|d| {
                    let vendor = cstr(d, u32at(d, 12).unwrap_or(0));
                    let product = cstr(d, u32at(d, 16).unwrap_or(0));
                    format!("{vendor} {product}").trim().to_owned()
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("Disk {index}"));
            if let Some(v) = query(h, 52) {
                if v.len() >= 24 {
                    let count = u16::from_le_bytes([v[12], v[13]]) as usize;
                    let mut primary = None;
                    let mut other: Option<f32> = None;
                    for i in 0..count.min(32) {
                        let p = 24 + i * 16;
                        if p + 16 > v.len() {
                            break;
                        }
                        let sensor = u16::from_le_bytes([v[p], v[p + 1]]);
                        let temp = i16::from_le_bytes([v[p + 2], v[p + 3]]) as f32;
                        if !(-30.0..=125.0).contains(&temp) {
                            continue;
                        }
                        if sensor == 0 {
                            primary = Some(temp)
                        } else {
                            other = Some(other.map_or(temp, |s| s.max(temp)));
                        }
                    }
                    drives.push(DriveTemp {
                        index,
                        name,
                        primary,
                        other_max: other,
                    });
                }
            }
            CloseHandle(h);
        }
        drives
    }
}
fn update_drives(m: &mut Metrics, drives: Vec<DriveTemp>) {
    let primary = drives
        .iter()
        .filter_map(|d| d.primary.map(|t| (t, &d.name)))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    m.storage_temp = primary.map(|p| p.0);
    m.storage_name = primary.map(|p| p.1.clone()).unwrap_or_default();
    m.storage_other_max = drives
        .iter()
        .filter_map(|d| d.other_max)
        .max_by(|a, b| a.total_cmp(b));
    m.drive_temps = drives;
}
pub fn format_clock(hour: u16, minute: u16, second: u16, seconds: bool, twelve: bool) -> String {
    let h = if twelve {
        let v = hour % 12;
        if v == 0 {
            12
        } else {
            v
        }
    } else {
        hour
    };
    let text = if seconds {
        format!("{h:02}:{minute:02}:{second:02}")
    } else {
        format!("{h:02}:{minute:02}")
    };
    if twelve {
        format!("{text} {}", if hour < 12 { "AM" } else { "PM" })
    } else {
        text
    }
}
pub fn clock_format(seconds: bool, twelve: bool) -> (String, String) {
    unsafe {
        let mut t: SYSTEMTIME = zeroed();
        GetLocalTime(&mut t);
        (
            format_clock(t.wHour, t.wMinute, t.wSecond, seconds, twelve),
            format!("{:02}.{:02}.{:04}", t.wDay, t.wMonth, t.wYear),
        )
    }
}
#[cfg(test)]
mod clock_tests {
    use super::*;
    #[test]
    fn noon_midnight_and_seconds() {
        assert_eq!(format_clock(0, 5, 2, true, true), "12:05:02 AM");
        assert_eq!(format_clock(12, 5, 2, false, true), "12:05 PM");
        assert_eq!(format_clock(23, 59, 59, true, true), "11:59:59 PM");
        assert_eq!(format_clock(0, 5, 2, true, false), "00:05:02");
    }
}
pub fn weekday_name(day: u16, ru: bool) -> &'static str {
    let n = day as usize % 7;
    if ru {
        [
            "Воскресенье",
            "Понедельник",
            "Вторник",
            "Среда",
            "Четверг",
            "Пятница",
            "Суббота",
        ][n]
    } else {
        [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ][n]
    }
}
pub fn weekday_from_date(year: u16, month: u16, day: u16) -> u16 {
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = year as i32 - if month < 3 { 1 } else { 0 };
    (y + y / 4 - y / 100 + y / 400 + t[(month.clamp(1, 12) - 1) as usize] + day as i32)
        .rem_euclid(7) as u16
}
pub fn local_weekday(ru: bool) -> &'static str {
    unsafe {
        let mut t: SYSTEMTIME = zeroed();
        GetLocalTime(&mut t);
        weekday_name(weekday_from_date(t.wYear, t.wMonth, t.wDay), ru)
    }
}
#[cfg(test)]
mod weekday_tests {
    use super::*;
    #[test]
    fn known_monday_and_localized_names() {
        assert_eq!(weekday_from_date(2026, 12, 28), 1);
        assert_eq!(weekday_name(1, true), "Понедельник");
        assert_eq!(weekday_name(1, false), "Monday");
        assert_eq!(weekday_from_date(2027, 1, 1), 5);
        assert_eq!(weekday_name(0, true), "Воскресенье");
    }
}
// Localized Windows installations: add counters in English through PDH, never parse localized UI.
// Task Manager's current standard CPU load is processor time. Processor Performance can exceed
// 100 during turbo and is relative to nominal rated speed; the product is explicitly an estimate.
use windows_sys::Win32::System::Performance::*;
#[derive(Default, Debug)]
struct WindowsCpuSample {
    load: Option<f32>,
    utility: Option<f32>,
    performance: Option<f32>,
    base: Option<f32>,
}
struct WindowsCpu {
    query: isize,
    load: isize,
    utility: isize,
    performance: isize,
    base: isize,
}
impl Drop for WindowsCpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
impl WindowsCpu {
    fn open() -> Option<Self> {
        unsafe {
            let mut query = 0;
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                return None;
            }
            let add = |name: &str| {
                let path = wide(&format!("\\Processor Information(_Total)\\{name}"));
                let mut counter = 0;
                if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
                    0
                } else {
                    counter
                }
            };
            let q = Self {
                query,
                load: add("% Processor Time"),
                utility: add("% Processor Utility"),
                performance: add("% Processor Performance"),
                base: add("Processor Frequency"),
            };
            if q.load == 0 && q.performance == 0 {
                return None;
            }
            let _ = PdhCollectQueryData(query);
            Some(q)
        }
    }
    fn sample(&self) -> WindowsCpuSample {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return WindowsCpuSample::default();
            }
            let read = |h: isize| {
                if h == 0 {
                    return None;
                }
                let mut v: PDH_FMT_COUNTERVALUE = std::mem::zeroed();
                let st = PdhGetFormattedCounterValue(
                    h,
                    PDH_FMT_DOUBLE | 0x8000,
                    std::ptr::null_mut(),
                    &mut v,
                );
                if st != 0 || v.CStatus > 1 {
                    return None;
                }
                let x = v.Anonymous.doubleValue as f32;
                if x.is_finite() && x >= 0. {
                    Some(x)
                } else {
                    None
                }
            };
            WindowsCpuSample {
                load: read(self.load).map(|x| x.clamp(0., 100.)),
                utility: read(self.utility),
                performance: read(self.performance),
                base: read(self.base),
            }
        }
    }
}
fn estimate_windows_mhz(base: Option<f32>, nominal: Option<f32>, perf: Option<f32>) -> Option<f32> {
    let n = base
        .filter(|v| v.is_finite() && *v >= 100. && *v < 20000.)
        .or(nominal.filter(|v| v.is_finite() && *v >= 100. && *v < 20000.))?;
    let p = perf.filter(|v| v.is_finite() && *v > 0. && *v <= 500.)?;
    let hz = n * p / 100.;
    if hz >= 100. && hz <= 20000. {
        Some(hz)
    } else {
        None
    }
}
#[cfg(test)]
mod windows_source_tests {
    use super::*;
    #[test]
    fn boost_estimate_and_unavailable() {
        assert_eq!(
            estimate_windows_mhz(Some(3700.), None, Some(125.)),
            Some(4625.)
        );
        assert!(estimate_windows_mhz(Some(3700.), None, None).is_none());
        assert!(estimate_windows_mhz(None, None, Some(120.)).is_none());
    }
    #[test]
    fn pdh_native_samples() {
        if let Some(q) = WindowsCpu::open() {
            for _ in 0..10 {
                thread::sleep(Duration::from_millis(800));
                let s = q.sample();
                println!(
                    "PDH {s:?} estimate={:?}",
                    estimate_windows_mhz(s.base, nominal_mhz(), s.performance)
                );
            }
        } else {
            println!("PDH unavailable");
        }
    }
}
// SMBIOS Type 17, Configured Memory Speed; data rate (MT/s), not live oscillator speed.
// Return unavailable if modules disagree or field is unknown.
fn configured_memory_rate(raw: &[u8]) -> Option<f32> {
    if raw.len() < 8 {
        return None;
    }
    let n = u32::from_le_bytes(raw[4..8].try_into().ok()?) as usize;
    let end = 8usize.checked_add(n)?.min(raw.len());
    let mut i = 8;
    let mut rate = None;
    while i + 4 <= end {
        let kind = raw[i];
        let len = raw[i + 1] as usize;
        if len < 4 || i + len > end {
            return None;
        }
        if kind == 17 && len >= 0x22 {
            let size = u16::from_le_bytes(raw[i + 12..i + 14].try_into().ok()?);
            if size != 0 {
                let speed = u16::from_le_bytes(raw[i + 0x20..i + 0x22].try_into().ok()?);
                if speed == 0 || speed == 0xffff {
                    return None;
                }
                if rate.is_some_and(|v| v != speed) {
                    return None;
                }
                rate = Some(speed);
            }
        }
        if kind == 127 {
            break;
        }
        i += len;
        while i + 1 < end && !(raw[i] == 0 && raw[i + 1] == 0) {
            i += 1;
        }
        i += 2;
    }
    rate.map(|v| v as f32)
}
fn memory_rate() -> Option<f32> {
    unsafe {
        let provider = u32::from_be_bytes(*b"RSMB");
        let n = GetSystemFirmwareTable(provider, 0, std::ptr::null_mut(), 0);
        if n < 8 || n > 4 * 1024 * 1024 {
            return None;
        }
        let mut buf = vec![0u8; n as usize];
        let got = GetSystemFirmwareTable(provider, 0, buf.as_mut_ptr().cast(), n);
        if got != n {
            return None;
        }
        configured_memory_rate(&buf)
    }
}
#[cfg(test)]
mod memory_rate_tests {
    use super::*;
    #[test]
    fn real_memory_rate() {
        println!("Configured memory MT/s: {:?}", memory_rate());
    }
}
// A single optional producer: the physical Moniknator's already-running LHM bridge.
// Local current-user data only. Never starts a driver, service, elevated process or writes to this file.
#[derive(Clone, Debug, Default, DeJson)]
#[nserde(default)]
struct SharedCpu {
    schema: u32,
    unix_ms: u64,
    cpu_temp: Option<f32>,
    cpu_power: Option<f32>,
    cpu_fan: Option<f32>,
    cpu_mhz: Option<f32>,
    source: String,
}
fn finite_bound(v: Option<f32>, lo: f32, hi: f32) -> Option<f32> {
    v.filter(|x| x.is_finite() && *x >= lo && *x <= hi)
}
fn parse_shared_cpu(text: &str, now: u64) -> Option<SharedCpu> {
    if text.len() > 4096 {
        return None;
    }
    let mut s = SharedCpu::deserialize_json(text).ok()?;
    if s.schema != 1
        || s.source != "LHM"
        || s.unix_ms == 0
        || s.unix_ms > now.saturating_add(1000)
        || now.saturating_sub(s.unix_ms) > 5000
    {
        return None;
    }
    s.cpu_temp = finite_bound(s.cpu_temp, -40., 150.);
    s.cpu_power = finite_bound(s.cpu_power, 0., 2000.);
    s.cpu_fan = finite_bound(s.cpu_fan, 0., 30000.);
    s.cpu_mhz = finite_bound(s.cpu_mhz, 1., 12000.);
    Some(s)
}
fn shared_cpu() -> Option<SharedCpu> {
    use std::io::Read;
    let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("MoniknatorRust")
        .join("shared-sensors-v1.json");
    let f = std::fs::File::open(path).ok()?;
    if !f.metadata().ok()?.is_file() || f.metadata().ok()?.len() > 4096 {
        return None;
    }
    let mut text = String::new();
    f.take(4097).read_to_string(&mut text).ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis() as u64;
    parse_shared_cpu(&text, now)
}
fn apply_shared_cpu(m: &mut Metrics, s: Option<SharedCpu>) {
    let s = s.unwrap_or_default();
    m.shared_cpu_stamp = (s.unix_ms > 0).then_some(s.unix_ms);
    m.cpu_temp = s.cpu_temp;
    m.cpu_power = s.cpu_power;
    m.cpu_fan = s.cpu_fan;
    m.cpu_mhz = s.cpu_mhz;
    m.sensor_status = if [m.cpu_temp, m.cpu_power, m.cpu_fan, m.cpu_mhz]
        .iter()
        .any(Option::is_some)
    {
        "Windows / NVML + shared LHM"
    } else {
        "Native Windows / NVML"
    }
    .into();
}
#[cfg(test)]
mod shared_cpu_tests {
    use super::*;
    #[test]
    fn validates_age_schema_source_and_ranges() {
        let now = 10000;
        let base = r#"{"schema":1,"unix_ms":9999,"cpu_temp":62.4,"cpu_power":47,"cpu_fan":1234,"cpu_mhz":4810,"source":"LHM"}"#;
        let s = parse_shared_cpu(base, now).unwrap();
        assert_eq!(s.cpu_temp, Some(62.4));
        assert_eq!(s.cpu_fan, Some(1234.));
        assert!(parse_shared_cpu(base, 16000).is_none());
        assert!(parse_shared_cpu(base, 8998).is_none());
        assert!(parse_shared_cpu(&base.replace("LHM", "unknown"), now).is_none());
        assert!(parse_shared_cpu(&base.replace("\"schema\":1", "\"schema\":2"), now).is_none());
        assert_eq!(
            parse_shared_cpu(&base.replace("62.4", "999"), now)
                .unwrap()
                .cpu_temp,
            None
        );
        assert!(parse_shared_cpu(&"x".repeat(4097), now).is_none());
        let mut m = Metrics::default();
        apply_shared_cpu(&mut m, Some(s));
        assert_eq!(m.cpu_power, Some(47.));
        apply_shared_cpu(&mut m, None);
        assert!([m.cpu_temp, m.cpu_power, m.cpu_fan, m.cpu_mhz]
            .iter()
            .all(Option::is_none));
    }
}
pub fn expire_shared_cpu(m: &mut Metrics) {
    if let Some(ts) = m.shared_cpu_stamp {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_millis() as u64);
        if now.is_none_or(|now| ts > now.saturating_add(1000) || now.saturating_sub(ts) > 5000) {
            apply_shared_cpu(m, None);
        }
    }
}
pub fn shared_sensor_available() -> bool {
    shared_cpu().is_some_and(|s| {
        [s.cpu_temp, s.cpu_power, s.cpu_fan, s.cpu_mhz]
            .iter()
            .any(Option::is_some)
    })
}
// All known legacy physical versions lack the shared lock. If any physical instance is
// running but no fresh data is visible, do not request an independent provider.
pub fn physical_sensor_app_running() -> bool {
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if h == INVALID_HANDLE_VALUE {
            return true;
        }
        let mut e: PROCESSENTRY32W = zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(h, &mut e);
        let mut found = false;
        while ok != 0 {
            let n = e
                .szExeFile
                .iter()
                .position(|v| *v == 0)
                .unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..n]).to_ascii_lowercase();
            if matches!(
                name.as_str(),
                "moniknatorrust.exe" | "moniknator.exe" | "moniknator-rust.exe"
            ) {
                found = true;
                break;
            }
            ok = Process32NextW(h, &mut e);
        }
        CloseHandle(h);
        found
    }
}
fn owner_start_ms() -> Option<u64> {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    unsafe {
        let (mut c, mut e, mut k, mut u) = (zeroed(), zeroed(), zeroed(), zeroed());
        if GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) == 0 {
            return None;
        }
        ft(c).checked_sub(116444736000000000).map(|v| v / 10000)
    }
}
struct OwnProvider {
    event: usize,
    process: usize,
    started: Instant,
}
static OWN_PROVIDER_EVENT: std::sync::Mutex<Option<OwnProvider>> = std::sync::Mutex::new(None);
pub fn own_provider_requested() -> bool {
    OWN_PROVIDER_EVENT
        .lock()
        .map(|m| m.is_some())
        .unwrap_or(false)
}
// Called solely by the explicit UI button, never at startup or a background timer.
pub fn request_standalone_sensors(ru: bool, hwnd: HWND) -> Result<String, String> {
    let tr = |en: &str, rus: &str| if ru { rus.to_owned() } else { en.to_owned() };
    if let Ok(mut event) = OWN_PROVIDER_EVENT.lock() {
        if let Some(h) = event.take() {
            unsafe {
                windows_sys::Win32::System::Threading::SetEvent(h.event as HANDLE);
                CloseHandle(h.event as HANDLE);
                CloseHandle(h.process as HANDLE);
            }
            return Ok(tr(
                "Own hardware provider stop requested",
                "Собственный источник остановлен",
            ));
        }
    }
    if shared_sensor_available() {
        return Ok(tr(
            "Existing hardware provider already active",
            "Аппаратный источник уже работает",
        ));
    }
    if physical_sensor_app_running() {
        return Err(tr(
            "Physical monitor is running. Enable its local shared sensor source first.",
            "Физический монитор запущен. Включите общий источник датчиков в нём.",
        ));
    }
    let start = owner_start_ms().ok_or_else(|| {
        tr(
            "Cannot verify application identity",
            "Не удалось проверить процесс",
        )
    })?;
    let root = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_owned()))
        .ok_or_else(|| tr("Application path unavailable", "Путь программы недоступен"))?;
    let dir = root.join("sensor-provider");
    let provider = dir.join("MoniknatorSensorBridge.exe");
    let dll = dir.join("MoniknatorSensorBridge.dll");
    let event_name = format!(
        "Local\\VirtualMoniknatorSensorsStop-{}-{}",
        std::process::id(),
        start
    );
    let args = format!(
        "--shared-provider --owner-pid {} --owner-start-utc-ms {} --stop-event {}",
        std::process::id(),
        start,
        event_name
    );
    let (exe, args) = if provider.is_file() {
        (provider, args)
    } else if dll.is_file() {
        let dotnet = PathBuf::from(
            std::env::var_os("ProgramFiles")
                .ok_or_else(|| tr("Program Files unavailable", "Program Files недоступен"))?,
        )
        .join("dotnet")
        .join("dotnet.exe");
        if !dotnet.is_file() {
            return Err(tr(
                "Install .NET 10 Runtime or use the self-contained package",
                "Нужен .NET 10 Runtime или автономный пакет",
            ));
        }
        (dotnet, format!("\"{}\" {}", dll.display(), args))
    } else {
        return Err(tr(
            "Hardware provider package is missing",
            "Пакет аппаратного источника отсутствует",
        ));
    };
    use windows_sys::Win32::UI::{
        Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW},
        WindowsAndMessaging::SW_HIDE,
    };
    let event = unsafe {
        windows_sys::Win32::System::Threading::CreateEventW(
            null_mut(),
            1,
            0,
            wide(&event_name).as_ptr(),
        )
    };
    if event.is_null() {
        return Err(tr(
            "Cannot create local provider control event",
            "Не удалось создать сигнал управления источником",
        ));
    }
    let verb = wide("runas");
    let file = wide(&exe.to_string_lossy());
    let parameters = wide(&args);
    let working = wide(&dir.to_string_lossy());
    let mut sei: SHELLEXECUTEINFOW = unsafe { zeroed() };
    sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = SEE_MASK_NOCLOSEPROCESS;
    sei.hwnd = hwnd;
    sei.lpVerb = verb.as_ptr();
    sei.lpFile = file.as_ptr();
    sei.lpParameters = parameters.as_ptr();
    sei.lpDirectory = working.as_ptr();
    sei.nShow = SW_HIDE;
    let result = unsafe { ShellExecuteExW(&mut sei) };
    if result == 0 || sei.hProcess.is_null() {
        unsafe {
            CloseHandle(event);
        }
        return Err(tr(
            "Hardware provider was not launched (UAC cancelled or unavailable)",
            "Аппаратный источник не запущен (UAC отменён или недоступен)",
        ));
    }
    if let Ok(mut guard) = OWN_PROVIDER_EVENT.lock() {
        *guard = Some(OwnProvider {
            event: event as usize,
            process: sei.hProcess as usize,
            started: Instant::now(),
        });
    } else {
        unsafe {
            windows_sys::Win32::System::Threading::SetEvent(event);
            CloseHandle(event);
            CloseHandle(sei.hProcess);
        }
        return Err(tr(
            "Cannot control own provider",
            "Не удалось управлять источником",
        ));
    }
    Ok(tr(
        "Hardware provider requested; readings appear when ready",
        "Аппаратный источник запрошен; данные появятся после запуска",
    ))
} // Read only a fixed-size local diagnostic enum (no arbitrary messages or private paths).
#[derive(Default, DeJson)]
#[nserde(default)]
struct ProviderDiagnostic {
    schema: u32,
    unix_ms: u64,
    status: String,
}
fn provider_diagnostic() -> Option<String> {
    use std::io::Read;
    let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("MoniknatorRust")
        .join("shared-provider-status-v1.json");
    let f = std::fs::File::open(path).ok()?;
    let mut text = String::new();
    f.take(1025).read_to_string(&mut text).ok()?;
    if text.len() > 1024 {
        return None;
    }
    let d = ProviderDiagnostic::deserialize_json(&text).ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis() as u64;
    if d.schema != 1
        || now.saturating_sub(d.unix_ms) > 30000
        || d.unix_ms > now.saturating_add(1000)
        || !matches!(
            d.status.as_str(),
            "admin_required"
                | "invalid_owner"
                | "physical_active"
                | "invalid_stop_event"
                | "stop_event_denied"
                | "mutex_busy"
                | "lhm_error"
                | "started"
                | "no_sensors"
                | "ready"
                | "stopped"
                | "yielded"
                | "missing_runtime"
                | "missing_dependencies"
        )
    {
        return None;
    }
    Some(d.status)
}
pub fn provider_feedback(ru: bool) -> Option<String> {
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, SetEvent, WaitForSingleObject,
    };
    let mut guard = OWN_PROVIDER_EVENT.lock().ok()?;
    let own = guard.as_ref()?;
    let ended = unsafe { WaitForSingleObject(own.process as HANDLE, 0) == WAIT_OBJECT_0 };
    let timed = own.started.elapsed() > Duration::from_secs(20) && !shared_sensor_available();
    if !ended && !timed {
        return None;
    }
    let own = guard.take()?;
    let mut code = 0;
    unsafe {
        GetExitCodeProcess(own.process as HANDLE, &mut code);
        if timed {
            SetEvent(own.event as HANDLE);
        }
        CloseHandle(own.event as HANDLE);
        CloseHandle(own.process as HANDLE);
    }
    if shared_sensor_available() || physical_sensor_app_running() {
        return Some(
            if ru {
                "Используется действующий общий источник"
            } else {
                "Using the existing shared provider"
            }
            .into(),
        );
    }
    let reason = provider_diagnostic().unwrap_or_else(|| {
        if timed {
            "timeout".into()
        } else {
            format!("exit {code}")
        }
    });
    Some(if ru {
        format!("Датчики не запущены ({reason}). Можно повторить.")
    } else {
        format!("Sensors not running ({reason}). Click to retry.")
    })
}

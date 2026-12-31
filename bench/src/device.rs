//! The phone by itself: its processor, memory and storage, how warm it is, and what it is.
//! What a phone does not tell is left out, and never guessed.
use std::fs::{self, File, OpenOptions};
use std::hint::black_box;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const MB: usize = 1024 * 1024;

/// What `measure` finds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Device {
    /// Million steps a second, by one thread and by all of them at once.
    pub one: f64,
    pub all: f64,
    pub threads: usize,
    /// Memory copied, GB a second.
    pub memory: f64,
    pub storage: Option<Storage>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Storage {
    /// MB a second.
    pub write: f64,
    /// MB a second, and pieces of 4 KB from here and there a second. None where the file could not be
    /// put out of memory first: that would have measured memory.
    pub read: Option<f64>,
    pub pieces: Option<f64>,
}

/// Takes about ten seconds. `folder` holds one file for a while. Stops early when `stop` is set.
pub fn measure(folder: &Path, stop: &AtomicBool) -> Device {
    let threads = thread::available_parallelism().map_or(1, usize::from);
    // The best of many short goes: the first may be on a slow core, or before the core has sped up.
    let one = (0..16).map(|_| pace(Duration::from_millis(150), stop)).fold(0.0, f64::max);
    let all = thread::scope(|s| {
        let each: Vec<_> = (0..threads).map(|_| s.spawn(|| pace(Duration::from_secs(2), stop))).collect();
        each.into_iter().filter_map(|t| t.join().ok()).sum()
    });
    let memory = copy(stop);
    let storage = storage(&folder.join("storage-test.tmp"), stop);
    Device { one, all, threads, memory, storage }
}

/// Million steps a second. A step is a bit of what a game does: whole numbers, decimals and look-ups.
fn pace(time: Duration, stop: &AtomicBool) -> f64 {
    let mut table = [0u32; 4096];
    let (mut x, mut p) = (0x9E37_79B9_u32, [0.1f32, 0.2, 0.3, 1.0]);
    let (began, mut steps) = (Instant::now(), 0u64);
    while began.elapsed() < time && !stop.load(Ordering::Relaxed) {
        for _ in 0..20_000 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let slot = &mut table[(x & 4095) as usize];
            *slot = slot.wrapping_add(x);
            let k = (*slot >> 24) as f32 * 0.001;
            p = [p[1] * 0.98 + k, p[2] * 0.97 - k, p[3] * 0.99 + k, p[0] * 0.96 - p[1] * 0.01];
        }
        steps += 20_000;
        black_box((&table, p));
    }
    steps as f64 / 1e6 / began.elapsed().as_secs_f64()
}

/// GB a second, the best of what fits in a second.
fn copy(stop: &AtomicBool) -> f64 {
    let from = vec![7u8; 32 * MB];
    let mut to = vec![1u8; 32 * MB];
    let (began, mut best) = (Instant::now(), 0f64);
    while began.elapsed() < Duration::from_secs(1) && !stop.load(Ordering::Relaxed) {
        let start = Instant::now();
        to.copy_from_slice(black_box(&from));
        black_box(&mut to);
        best = best.max(from.len() as f64 / 1e9 / start.elapsed().as_secs_f64());
    }
    best
}

fn storage(file: &Path, stop: &AtomicBool) -> Option<Storage> {
    let found = try_storage(file, stop);
    let _ = fs::remove_file(file);
    found.ok()
}

fn try_storage(path: &Path, stop: &AtomicBool) -> std::io::Result<Storage> {
    const SIZE: usize = 64;
    // No two blocks alike, or a storage that packs its data would look faster than it is.
    let mut x = 88_172_645_463_325_252_u64;
    let mut block: Vec<u8> = (0..MB / 8)
        .flat_map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x.to_le_bytes()
        })
        .collect();
    let mut file = OpenOptions::new().create(true).truncate(true).read(true).write(true).open(path)?;
    let began = Instant::now();
    for i in 0..SIZE {
        if stop.load(Ordering::Relaxed) {
            return Err(std::io::ErrorKind::Interrupted.into());
        }
        block[..8].copy_from_slice(&i.to_le_bytes());
        file.write_all(&block)?;
    }
    file.sync_all()?;
    let write = SIZE as f64 * MB as f64 / 1e6 / began.elapsed().as_secs_f64();

    let mut found = Storage { write, read: None, pieces: None };
    if forget(&file) {
        file.seek(SeekFrom::Start(0))?;
        let began = Instant::now();
        while file.read(&mut block)? > 0 {}
        found.read = Some(SIZE as f64 * MB as f64 / 1e6 / began.elapsed().as_secs_f64());
    }
    if forget(&file) {
        let (began, mut n, mut piece) = (Instant::now(), 0, [0u8; 4096]);
        while n < 4000 && began.elapsed() < Duration::from_secs(1) && !stop.load(Ordering::Relaxed) {
            // Every piece once at the most, in an order that nothing can read ahead of.
            let at = (n * 7919) % (SIZE * MB / 4096);
            file.seek(SeekFrom::Start(at as u64 * 4096))?;
            file.read_exact(&mut piece)?;
            n += 1;
        }
        found.pieces = Some(n as f64 / began.elapsed().as_secs_f64());
    }
    Ok(found)
}

/// Asks the system to drop the file from memory, so that reading it reads the storage.
#[cfg(all(any(target_os = "linux", target_os = "android"), target_pointer_width = "64"))]
fn forget(file: &File) -> bool {
    use std::os::fd::AsRawFd;
    unsafe extern "C" {
        fn posix_fadvise(fd: i32, offset: i64, len: i64, advice: i32) -> i32;
    }
    const DONTNEED: i32 = 4;
    // SAFETY: the file is open for as long as the call runs, and the call touches no memory of ours.
    file.sync_all().is_ok() && unsafe { posix_fadvise(file.as_raw_fd(), 0, 0, DONTNEED) } == 0
}
#[cfg(not(all(any(target_os = "linux", target_os = "android"), target_pointer_width = "64")))]
fn forget(_: &File) -> bool {
    false
}

/// One look at the phone while it works.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// Seconds since the first.
    pub at: f64,
    /// Memory the game has, MB.
    pub memory: Option<f64>,
    /// Android's own word for the heat, 0 (none) to 6 (it switches off).
    pub heat: Option<i32>,
    /// How near it is to being slowed down for its heat: 1 is there.
    pub near: Option<f32>,
    /// Percent.
    pub battery: Option<f64>,
}

/// Looks every two seconds, on a thread of its own: asking Android takes a moment that would show in a frame.
pub struct Watch {
    looks: Arc<Mutex<Vec<Look>>>,
    stop: Arc<AtomicBool>,
}

impl Watch {
    pub fn start() -> Watch {
        let watch = Watch { looks: Arc::default(), stop: Arc::default() };
        let (looks, stop) = (watch.looks.clone(), watch.stop.clone());
        let _ = thread::Builder::new().name("bench-watch".into()).spawn(move || {
            let (began, thermal) = (Instant::now(), Thermal::open());
            while !stop.load(Ordering::Relaxed) {
                let look = Look {
                    at: began.elapsed().as_secs_f64(),
                    memory: memory("VmRSS:"),
                    heat: thermal.as_ref().and_then(Thermal::status),
                    near: thermal.as_ref().and_then(Thermal::near),
                    battery: battery(),
                };
                looks.lock().unwrap_or_else(PoisonError::into_inner).push(look);
                for _ in 0..20 {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
        });
        watch
    }

    pub fn looks(&self) -> Vec<Look> {
        self.looks.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// MB, from the line of `/proc/self/status` that begins so.
pub fn memory(line: &str) -> Option<f64> {
    kilobytes(&fs::read_to_string("/proc/self/status").ok()?, line)
}

/// MB the phone has.
pub fn all_memory() -> Option<f64> {
    kilobytes(&fs::read_to_string("/proc/meminfo").ok()?, "MemTotal:")
}

fn kilobytes(text: &str, line: &str) -> Option<f64> {
    let rest = text.lines().find_map(|l| l.strip_prefix(line))?;
    Some(rest.split_whitespace().next()?.parse::<f64>().ok()? / 1024.0)
}

/// Seconds of processor time the game has used, all its threads together.
pub fn busy() -> Option<f64> {
    seconds(&fs::read_to_string("/proc/self/stat").ok()?)
}

fn seconds(stat: &str) -> Option<f64> {
    // The name, in brackets, may have spaces in it. After it the times are the 12th and the 13th.
    let mut rest = stat.rsplit_once(')')?.1.split_whitespace().skip(11);
    let ticks: f64 = rest.next()?.parse::<f64>().ok()? + rest.next()?.parse::<f64>().ok()?;
    Some(ticks / 100.0)
}

fn battery() -> Option<f64> {
    let text = fs::read_to_string("/sys/class/power_supply/battery/capacity").ok()?;
    text.trim().parse().ok().filter(|p| (0.0..=100.0).contains(p))
}

/// What the phone, its chip and its system are called.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub device: Option<String>,
    pub chip: Option<String>,
    pub system: Option<String>,
}

#[cfg(target_os = "android")]
impl About {
    pub fn read() -> About {
        let (maker, model) = (property("ro.product.manufacturer"), property("ro.product.model"));
        let device = match (maker, model) {
            (Some(maker), Some(model)) if !model.to_lowercase().starts_with(&maker.to_lowercase()) => {
                Some(format!("{maker} {model}"))
            }
            (_, model) => model,
        };
        let chip = [property("ro.soc.manufacturer"), property("ro.soc.model")].into_iter().flatten();
        let chip = chip.collect::<Vec<_>>().join(" ");
        About {
            device,
            chip: if chip.is_empty() { property("ro.board.platform") } else { Some(chip) },
            system: property("ro.build.version.release").map(|v| format!("Android {v}")),
        }
    }
}

#[cfg(target_os = "android")]
fn property(name: &str) -> Option<String> {
    use std::ffi::{CStr, CString, c_char, c_int};
    unsafe extern "C" {
        fn __system_property_get(name: *const c_char, value: *mut c_char) -> c_int;
    }
    let name = CString::new(name).ok()?;
    // Android's PROP_VALUE_MAX is 92, its closing zero included.
    let mut value = [0 as c_char; 128];
    // SAFETY: the name ends with a zero, and the value has room for the longest one there is.
    let text = unsafe {
        __system_property_get(name.as_ptr(), value.as_mut_ptr());
        CStr::from_ptr(value.as_ptr())
    };
    let text = text.to_string_lossy().trim().to_owned();
    (!text.is_empty()).then_some(text)
}

#[cfg(not(target_os = "android"))]
impl About {
    pub fn read() -> About {
        let text = |file: &str| fs::read_to_string(file).ok();
        let named = |file: &str, line: &str, split: char| {
            let text = text(file)?;
            let line = text.lines().find(|l| l.starts_with(line))?;
            Some(line.split_once(split)?.1.trim().trim_matches('"').to_owned())
        };
        About {
            device: text("/sys/class/dmi/id/product_name").map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()),
            chip: named("/proc/cpuinfo", "model name", ':'),
            system: named("/etc/os-release", "PRETTY_NAME", '=').or_else(|| Some(std::env::consts::OS.to_owned())),
        }
    }
}

/// Android's word on heat (`AThermal`). It is looked up while running, for phones that are too old to have it.
#[cfg(target_os = "android")]
struct Thermal {
    manager: *mut std::ffi::c_void,
    status: unsafe extern "C" fn(*mut std::ffi::c_void) -> i32,
    near: Option<unsafe extern "C" fn(*mut std::ffi::c_void, i32) -> f32>,
}

#[cfg(target_os = "android")]
impl Thermal {
    fn open() -> Option<Thermal> {
        use std::ffi::{CStr, c_char, c_int, c_void};
        unsafe extern "C" {
            fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
            fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
        }
        const NOW: c_int = 2;
        // SAFETY: the names are those of the NDK's thermal.h, and so are the kinds of the functions. The
        // library stays open for as long as the game runs, and nothing found in it is used if it is null.
        unsafe {
            let library = dlopen(c"libandroid.so".as_ptr(), NOW);
            if library.is_null() {
                return None;
            }
            let find = |name: &CStr| Some(dlsym(library, name.as_ptr())).filter(|f| !f.is_null());
            let acquire: unsafe extern "C" fn() -> *mut c_void =
                std::mem::transmute(find(c"AThermal_acquireManager")?);
            let status = std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void) -> i32>(find(
                c"AThermal_getCurrentThermalStatus",
            )?);
            let near = find(c"AThermal_getThermalHeadroom")
                .map(|f| std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, i32) -> f32>(f));
            let manager = acquire();
            (!manager.is_null()).then_some(Thermal { manager, status, near })
        }
    }

    fn status(&self) -> Option<i32> {
        // SAFETY: the manager is the one `open` was given, and it is never let go of.
        Some(unsafe { (self.status)(self.manager) }).filter(|s| (0..=6).contains(s))
    }

    fn near(&self) -> Option<f32> {
        // SAFETY: as in `status`. It is asked every two seconds: more often than once a second it does not answer.
        self.near.map(|near| unsafe { near(self.manager, 0) }).filter(|n| n.is_finite() && *n >= 0.0)
    }
}

#[cfg(not(target_os = "android"))]
struct Thermal;

#[cfg(not(target_os = "android"))]
impl Thermal {
    fn open() -> Option<Thermal> {
        None
    }
    fn status(&self) -> Option<i32> {
        None
    }
    fn near(&self) -> Option<f32> {
        None
    }
}

/// Android's word for a heat.
pub fn heat(status: i32) -> &'static str {
    ["none", "light", "moderate", "severe", "critical", "emergency", "shutdown"]
        .get(usize::try_from(status).unwrap_or(0))
        .copied()
        .unwrap_or("none")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_what_linux_and_android_write() {
        let status = "Name:\tgame\nVmHWM:\t  2097152 kB\nVmRSS:\t  1048576 kB\n";
        assert_eq!(kilobytes(status, "VmRSS:"), Some(1024.0));
        assert_eq!(kilobytes(status, "VmHWM:"), Some(2048.0));
        assert_eq!(kilobytes("", "VmRSS:"), None);
        let stat = "42 (a (b) c) S 1 2 3 4 5 6 7 8 9 10 250 150 0 0 20 0 9";
        assert_eq!(seconds(stat), Some(4.0));
        assert_eq!(seconds("nothing"), None);
    }

    #[test]
    fn the_device_is_measured_and_no_file_is_left() {
        let folder = std::env::temp_dir().join(format!("starling-bench-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let d = measure(&folder, &AtomicBool::new(false));
        assert!(d.one > 1.0 && d.all > 1.0 && d.memory > 0.05 && d.threads > 0, "{d:?}");
        assert!(d.storage.unwrap().write > 0.0);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        fs::remove_dir(&folder).unwrap();
    }

    #[test]
    fn it_stops_when_it_is_told_to() {
        let began = Instant::now();
        let d = measure(&std::env::temp_dir(), &AtomicBool::new(true));
        assert!(began.elapsed() < Duration::from_secs(2));
        assert_eq!(d.storage, None);
    }

    #[test]
    fn heat_has_a_word() {
        assert_eq!([heat(0), heat(3), heat(-1), heat(9)], ["none", "severe", "none", "none"]);
    }
}

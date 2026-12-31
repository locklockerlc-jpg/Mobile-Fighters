//! What a run needs of the game. Falcon gives it to the real mod, and the tests bring one of their own.

pub trait Game {
    fn teleport(&mut self, at: [f64; 3], yaw: f32, pitch: f32);
    /// Where the player's feet are.
    fn at(&mut self) -> [f64; 3];
    /// Blocks a tick.
    fn velocity(&mut self, v: [f64; 3]);
    /// Whether the column of land at these blocks is in memory.
    fn loaded(&mut self, x: i32, z: i32) -> bool;
    /// Fills a box, but only where there is `only` now. False where the land is not there.
    fn fill(&mut self, from: [i32; 3], to: [i32; 3], block: &str, only: &str) -> bool;
    fn mob(&mut self, kind: &str, at: [f64; 3]) -> bool;
    fn explode(&mut self, at: [f64; 3], power: f32);
    fn particles(&mut self, kind: &str, at: [f64; 3], count: i32);
}

/// Falcon's host functions, as docs/mods/api-reference.md lists them.
#[cfg(target_arch = "wasm32")]
pub mod falcon {
    use super::Game;

    #[link(wasm_import_module = "falcon")]
    unsafe extern "C" {
        fn log(level: i32, text: *const u8, len: usize) -> i32;
        fn hud_text(align: i32, x: i32, y: i32, argb: u32, shadow: i32, text: *const u8, len: usize) -> i32;
        fn hud_rect(x0: i32, y0: i32, x1: i32, y1: i32, argb: u32) -> i32;
        fn hud_size(to: *mut i32, bytes: usize) -> i32;
        fn world_open() -> i32;
        fn world_fill(x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32, block: *const u8, len: usize, mode: i32, only: *const u8, only_len: usize) -> i32;
        fn world_explode(x: f32, y: f32, z: f32, power: f32, fire: i32) -> i32;
        fn world_spawn_mob(kind: *const u8, len: usize, x: f32, y: f32, z: f32) -> i32;
        fn world_text(which: i32, to: *mut u8, cap: usize) -> i32;
        fn world_light(x: i32, y: i32, z: i32) -> i32;
        fn player_number(which: i32) -> f32;
        fn player_set_number(which: i32, value: f32) -> i32;
        fn player_teleport(x: f32, y: f32, z: f32, yaw: f32, pitch: f32, turn: i32) -> i32;
        fn player_set_velocity(x: f32, y: f32, z: f32) -> i32;
        fn particles_spawn(
            kind: *const u8, len: usize, x: f32, y: f32, z: f32, vx: f32, vy: f32, vz: f32, count: i32, spread: f32,
            speed: f32, lifetime: f32, size: f32, argb: u32, flags: i32,
        ) -> i32;
        fn register_key(name: *const u8, len: usize, category: *const u8, category_len: usize, key: i32, mouse: i32) -> i32;
        fn command_register(name: *const u8, len: usize, usage: *const u8, usage_len: usize) -> i32;
        fn chat_send(text: *const u8, len: usize) -> i32;
        fn config_set_number(key: *const u8, len: usize, value: f32) -> i32;
        fn config_get_number(key: *const u8, len: usize) -> f32;
        fn config_set_text(key: *const u8, len: usize, text: *const u8, text_len: usize) -> i32;
        fn config_get_text(key: *const u8, len: usize, to: *mut u8, cap: usize) -> i32;
    }

    // SAFETY, for all of these: Falcon checks every pointer and length against this module's memory
    // before it reads or writes there, and keeps none of them.

    pub fn write_log(text: &str) {
        unsafe { log(0, text.as_ptr(), text.len()) };
    }
    pub fn chat(text: &str) {
        unsafe { chat_send(text.as_ptr(), text.len()) };
    }
    /// `align`: 0 begins at x, 1 is centred on it, 2 ends there.
    pub fn text(align: i32, x: i32, y: i32, argb: u32, text: &str) {
        unsafe { hud_text(align, x, y, argb, 1, text.as_ptr(), text.len()) };
    }
    pub fn rect(x0: i32, y0: i32, x1: i32, y1: i32, argb: u32) {
        unsafe { hud_rect(x0, y0, x1, y1, argb) };
    }
    pub fn size() -> (i32, i32) {
        let mut to = [0; 2];
        unsafe { hud_size(to.as_mut_ptr(), 8) };
        (to[0], to[1])
    }
    pub fn key(name: &str, key: i32) -> i32 {
        let category = "key.categories.misc";
        unsafe { register_key(name.as_ptr(), name.len(), category.as_ptr(), category.len(), key, 0) }
    }
    pub fn command(name: &str) -> i32 {
        unsafe { command_register(name.as_ptr(), name.len(), name.as_ptr(), 0) }
    }
    pub fn number(key: &str) -> f32 {
        unsafe { config_get_number(key.as_ptr(), key.len()) }
    }
    pub fn set_number(key: &str, value: f32) {
        unsafe { config_set_number(key.as_ptr(), key.len(), value) };
    }
    pub fn config(key: &str) -> String {
        let mut to = [0; 1024];
        let len = unsafe { config_get_text(key.as_ptr(), key.len(), to.as_mut_ptr(), to.len()) };
        String::from_utf8_lossy(&to[..usize::try_from(len).unwrap_or(0).min(1024)]).into_owned()
    }
    pub fn set_config(key: &str, text: &str) {
        unsafe { config_set_text(key.as_ptr(), key.len(), text.as_ptr(), text.len()) };
    }
    pub fn open() -> bool {
        unsafe { world_open() == 1 }
    }
    pub fn world() -> String {
        let mut to = [0; 512];
        let len = unsafe { world_text(1, to.as_mut_ptr(), to.len()) };
        String::from_utf8_lossy(&to[..usize::try_from(len).unwrap_or(0).min(512)]).into_owned()
    }

    /// The numbers of `player_number` that are used here.
    pub const YAW: i32 = 4;
    pub const PITCH: i32 = 5;
    pub const GAME_TYPE: i32 = 13;
    pub const DIMENSION: i32 = 17;
    pub fn player(which: i32) -> f32 {
        unsafe { player_number(which) }
    }
    /// False where a server owns the world.
    pub fn set_game_type(to: f32) -> bool {
        unsafe { player_set_number(GAME_TYPE, to) >= 0 }
    }

    pub struct Falcon;

    impl Game for Falcon {
        fn teleport(&mut self, [x, y, z]: [f64; 3], yaw: f32, pitch: f32) {
            unsafe { player_teleport(x as f32, y as f32, z as f32, yaw, pitch, 1) };
        }
        fn at(&mut self) -> [f64; 3] {
            // 1 is the eye or the feet, as the version goes; 3 is the feet in each.
            [0, 3, 2].map(|i| f64::from(player(i)))
        }
        fn velocity(&mut self, [x, y, z]: [f64; 3]) {
            unsafe { player_set_velocity(x as f32, y as f32, z as f32) };
        }
        fn loaded(&mut self, x: i32, z: i32) -> bool {
            // `world_chunk_loaded` says yes to everything (1.5.2). There is no light to read where there is no land.
            unsafe { world_light(x, 64, z) >= 0 }
        }
        fn fill(&mut self, a: [i32; 3], b: [i32; 3], block: &str, only: &str) -> bool {
            unsafe {
                world_fill(a[0], a[1], a[2], b[0], b[1], b[2], block.as_ptr(), block.len(), 0, only.as_ptr(), only.len()) >= 0
            }
        }
        fn mob(&mut self, kind: &str, [x, y, z]: [f64; 3]) -> bool {
            unsafe { world_spawn_mob(kind.as_ptr(), kind.len(), x as f32, y as f32, z as f32) >= 0 }
        }
        fn explode(&mut self, [x, y, z]: [f64; 3], power: f32) {
            unsafe { world_explode(x as f32, y as f32, z as f32, power, 0) };
        }
        fn particles(&mut self, kind: &str, [x, y, z]: [f64; 3], count: i32) {
            let (kind, len) = (kind.as_ptr(), kind.len());
            unsafe { particles_spawn(kind, len, x as f32, y as f32, z as f32, 0.0, 0.0, 0.0, count, 9.0, 0.02, 2.0, 0.2, 0xFFFF_FFFF, 0) };
        }
    }
}

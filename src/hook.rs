//! ViceHook's C exports and the natives ViceSave calls. Windows only.
//!
//! Linked with `raw-dylib`, so no import library is needed. A native is called by its 64-bit id with its
//! arguments pushed as 8-byte cells; an entity takes two (ViceHook SDK, types.h). Ids are ViceHook's for game
//! build 1794606036 (1.0.2.1), from Kerosene's natives.h at 9bdbe08.

use std::ffi::{c_char, c_void, CString};

pub type KeyboardHandler = extern "C" fn(u32, u16, u8, i32, i32, i32, i32);

#[link(name = "ViceHook", kind = "raw-dylib")]
extern "C" {
    pub fn scriptRegister(module: *mut c_void, main: extern "C" fn());
    pub fn scriptUnregister(module: *mut c_void);
    fn scriptWait(ms: u32);
    fn nativeInit(id: u64);
    fn nativePush64(cell: u64);
    fn nativeCall() -> *const u64;
    fn nativeExists(id: u64) -> i32;
    fn showNotification(utf8: *const c_char);
    fn logLine(utf8: *const c_char);
    pub fn getGameVersion() -> u32;
    pub fn keyboardHandlerRegister(h: KeyboardHandler);
    pub fn keyboardHandlerUnregister(h: KeyboardHandler);
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Entity(pub u64, pub u64);

#[derive(Clone, Copy)]
pub enum A {
    I(i32),
    B(bool),
    E(Entity),
}

fn call(id: u64, args: &[A]) -> *const u64 {
    unsafe {
        nativeInit(id);
        for &a in args {
            match a {
                A::I(v) => nativePush64(v as u32 as u64),
                A::B(v) => nativePush64(v as u64),
                A::E(e) => {
                    nativePush64(e.0);
                    nativePush64(e.1);
                }
            }
        }
        nativeCall()
    }
}

pub fn call_bool(id: u64, args: &[A]) -> bool {
    unsafe { (*call(id, args) & 0xFF) != 0 }
}

pub fn call_i32(id: u64, args: &[A]) -> i32 {
    unsafe { *call(id, args) as u32 as i32 }
}

pub fn call_entity(id: u64, args: &[A]) -> Entity {
    let r = call(id, args);
    unsafe { Entity(*r, *r.add(1)) }
}

pub fn exists(id: u64) -> bool {
    unsafe { nativeExists(id) != 0 }
}

pub fn notify(msg: &str) {
    if let Ok(c) = CString::new(msg) {
        unsafe { showNotification(c.as_ptr()) }
    }
}

pub fn log(msg: &str) {
    if let Ok(c) = CString::new(format!("ViceSave: {msg}")) {
        unsafe { logLine(c.as_ptr()) }
    }
}

pub fn wait(ms: u32) {
    unsafe { scriptWait(ms) }
}

/// Without these ViceSave can't work, and stays idle.
pub mod need {
    /// guide: third-party name, unchecked in game.
    pub const QUEUE_SAVEGAME_OPERATION: u64 = 0x25B9A814D864F969;
    /// guide: third-party name, unchecked in game.
    pub const GET_STATUS_OF_SAVEGAME_OPERATION: u64 = 0x086AC7EAE4F9A5D4;
    /// verified-medium
    pub const PLAYER_PED_ID: u64 = 0x6471F11FF69D8A77;
    /// corroborated
    pub const GET_PLAYER_INDEX: u64 = 0x26A8372BB81C7A4F;

    pub const ALL: [(&str, u64); 4] = [
        ("_QUEUE_SAVEGAME_OPERATION", QUEUE_SAVEGAME_OPERATION),
        ("_GET_STATUS_OF_SAVEGAME_OPERATION", GET_STATUS_OF_SAVEGAME_OPERATION),
        ("PLAYER_PED_ID", PLAYER_PED_ID),
        ("GET_PLAYER_INDEX", GET_PLAYER_INDEX),
    ];
}

/// The safety checks. A missing one is skipped (and named in the log), the others still apply.
pub mod check {
    /// (int player) corroborated
    pub const IS_PLAYER_PLAYING: u64 = 0x93551A734004CA67;
    /// (Entity, BOOL) corroborated
    pub const IS_PED_DEAD_OR_DYING: u64 = 0x7736AFC7CCE82124;
    /// (int player): natives.h says Entity, Kerosene passes the player index. verified-medium
    pub const GET_PLAYER_WANTED_LEVEL: u64 = 0xF6740262543ACD06;
    /// () corroborated
    pub const GET_IS_LOADING_SCREEN_ACTIVE: u64 = 0x6F9A64F38E2B40A7;
    /// () corroborated
    pub const IS_SCREEN_FADED_OUT: u64 = 0x20D007B80AB8D37F;
    /// () corroborated
    pub const IS_PLAYER_SWITCH_IN_PROGRESS: u64 = 0xAD6886E212DF34E0;
    /// (Entity) corroborated
    pub const IS_ENTITY_IN_AIR: u64 = 0xB68DFF497791C813;
    /// (Entity) corroborated
    pub const IS_PED_RAGDOLL: u64 = 0xA7E3A4AAB81B1688;
    /// (Entity) corroborated
    pub const IS_PED_SWIMMING: u64 = 0xED6A4B3D621CD89C;

    pub const ALL: [(&str, u64); 9] = [
        ("IS_PLAYER_PLAYING", IS_PLAYER_PLAYING),
        ("IS_PED_DEAD_OR_DYING", IS_PED_DEAD_OR_DYING),
        ("GET_PLAYER_WANTED_LEVEL", GET_PLAYER_WANTED_LEVEL),
        ("GET_IS_LOADING_SCREEN_ACTIVE", GET_IS_LOADING_SCREEN_ACTIVE),
        ("IS_SCREEN_FADED_OUT", IS_SCREEN_FADED_OUT),
        ("IS_PLAYER_SWITCH_IN_PROGRESS", IS_PLAYER_SWITCH_IN_PROGRESS),
        ("IS_ENTITY_IN_AIR", IS_ENTITY_IN_AIR),
        ("IS_PED_RAGDOLL", IS_PED_RAGDOLL),
        ("IS_PED_SWIMMING", IS_PED_SWIMMING),
    ];
}

pub fn missing(list: &[(&'static str, u64)]) -> Vec<&'static str> {
    list.iter().filter(|(_, id)| !exists(*id)).map(|(n, _)| *n).collect()
}

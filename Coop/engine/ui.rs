use super::word;
use openzt_detour::generated::{bfuimgr, uicontrol, uielement};
pub fn element(id: i32) -> u32 {
    unsafe { bfuimgr::GET_ELEMENT_0.original()(0x638de0, id) }
}
pub fn shown(id: i32) -> bool {
    let p = element(id);
    p != 0 && (word(p + 124) & 17) == 0
}
pub fn show(id: i32, visible: bool) {
    let p = element(id);
    if p == 0 || shown(id) == visible {
        return;
    }
    unsafe {
        let slot = if visible { 0x4c } else { 0x48 };
        let f: unsafe extern "thiscall" fn(u32) = std::mem::transmute(word(word(p) + slot));
        f(p)
    }
}
pub fn text(id: i32) -> String {
    let p = element(id);
    if p == 0 {
        return String::new();
    }
    let start = word(p + 184);
    let end = word(p + 188);
    if start == 0 || end <= start || end - start > 512 {
        return String::new();
    }
    String::from_utf8_lossy(unsafe {
        std::slice::from_raw_parts(start as *const u8, (end - start) as usize)
    })
    .to_string()
}
pub fn write(id: i32, value: &str) {
    let p = element(id);
    if p == 0 || text(id) == value {
        return;
    }
    let mut buf = [0u32; 3];
    unsafe {
        let init: unsafe extern "thiscall" fn(*mut u32, u32, u32) =
            std::mem::transmute(0x401da8u32);
        let a = value.as_ptr() as u32;
        init(buf.as_mut_ptr(), a, a + value.len() as u32);
        uicontrol::SET_TEXT_0.original()(p, buf[0], buf[1], buf[2] as i32, 0);
        uielement::DIRTY.original()(p);
    }
}
pub fn edge(id: i32) -> bool {
    let p = element(id);
    if p == 0 || word(p + 124) & 27 != 8 {
        return false;
    }
    unsafe { uielement::SET_FLAG.original()(p, 8, 0) }
    true
}

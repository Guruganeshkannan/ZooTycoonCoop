mod net;
mod ui;
use openzt_detour::generated::{
    standalone::{GET_OPEN_FILE_NAME_A, GET_SAVE_FILE_NAME_A},
    ztapp::UPDATE_UI,
    ztui_gameopts::{LOAD_GAME, SAVE_GAME},
};
use openzt_detour_macro::detour_mod;
use std::{
    fs,
    io::Write,
    sync::atomic::{AtomicU8, Ordering},
    time::{Duration, Instant},
};
static OP: AtomicU8 = AtomicU8::new(0);
static LOAD_SUCCEEDED: AtomicU8 = AtomicU8::new(0);

fn load_session_zoo(operation: u8) -> bool {
    LOAD_SUCCEEDED.store(0, Ordering::Relaxed);
    OP.store(operation, Ordering::Relaxed);
    unsafe { openzt_detour::generated::ztui_startup::TRIGGER_LOAD.original()() };
    OP.store(0, Ordering::Relaxed);
    LOAD_SUCCEEDED.load(Ordering::Relaxed) != 0 && active()
}

pub fn record(line: &str) {
    if let Ok(mut f) = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(dir().join("coop-events.log"))
    {
        let _ = writeln!(f, "{}", line);
    }
}
unsafe fn filename(arg: u32, path: &str) -> bool {
    let full = dir().join(path);
    let Some(path) = full.to_str() else {
        return false;
    };
    let buf = unsafe { *((arg + 28) as *const *mut u8) };
    let size = unsafe { *((arg + 32) as *const u32) };
    if buf.is_null() || size <= path.len() as u32 {
        return false;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(path.as_ptr(), buf, path.len());
        *buf.add(path.len()) = 0;
    }
    true
}
#[detour_mod]
pub mod game {
    use super::*;

    #[detour(LOAD_GAME)]
    unsafe extern "stdcall" fn load_game() -> u32 {
        let result = unsafe { LOAD_GAME_DETOUR.call() };
        if matches!(OP.load(Ordering::Relaxed), 2 | 3) {
            LOAD_SUCCEEDED.store(result as u8, Ordering::Relaxed);
        }
        result
    }
    use openzt_detour::generated::{
        ztapp::UPDATE_SIM,
        ztmapview::{COMMIT_TERRAFORM, REMOVE_ENTITY_FROM_MAP_1},
    };
    #[detour(REMOVE_ENTITY_FROM_MAP_1)]
    unsafe extern "thiscall" fn remove(view: u32, e: u32, cost: f32, a: i8, b: u32, c: i8) {
        if !REPLAY.load(Ordering::Relaxed) && OP.load(Ordering::Relaxed) == 0 && e != 0 {
            ROOM.with(|slot| {
                if let Ok(mut room) = slot.try_borrow_mut()
                    && room.joined
                {
                    let t = word(e + 296);
                    if t != 0 && matches!(word(t), 0x63049c | 0x6303f4 | 0x6307e4 | 0x63034c) {
                        let mut packet = vec![b'D'];
                        let fields = [
                            room.epoch,
                            word(t),
                            kind_hash(t),
                            word(e + 276),
                            word(e + 280),
                            word(e + 300),
                            cost.to_bits(),
                            a as u32,
                            b & 255,
                            c as u32,
                        ];
                        for v in fields {
                            packet.extend(v.to_le_bytes())
                        }
                        room.send(packet)
                    }
                }
            })
        }
        unsafe { REMOVE_ENTITY_FROM_MAP_1_DETOUR.call(view, e, cost, a, b, c) }
    }
    #[detour(COMMIT_TERRAFORM)]
    unsafe extern "thiscall" fn terrain(view: u32, flag: bool) {
        unsafe { COMMIT_TERRAFORM_DETOUR.call(view, flag) }
        ROOM.with(|slot| {
            if let Ok(mut room) = slot.try_borrow_mut()
                && room.joined
            {
                let signature = terrain_signature();
                if room.terrain.is_some_and(|old| old != signature) {
                    room.terrain = Some(signature);
                    if room.host {
                        room.need_map = true;
                        room.loaded = Some(Instant::now())
                    } else {
                        room.status("Host edits terrain");
                        room.send(vec![b'R'])
                    }
                }
            }
        });
    }
    #[detour(UPDATE_SIM)]
    unsafe extern "thiscall" fn sim(this: u32, elapsed: i32) {
        if OP.load(Ordering::Relaxed) != 0 {
            return;
        }
        let mut steps = Vec::new();
        let guest = ROOM.with(|slot| {
            let Ok(mut room) = slot.try_borrow_mut() else {
                return false;
            };
            if !room.joined {
                return false;
            }
            if room.host {
                if !room.ready {
                    return true;
                }
                if word(this + 0x440) & 255 == 0
                    && word(0x638048) != 0
                    && word(word(0x638048) + 4) & 255 != 0
                    && (1..=5000).contains(&elapsed)
                {
                    room.elapsed.push(elapsed);
                }
                false
            } else {
                if word(this + 0x440) & 255 == 0 {
                    let n = room.elapsed.len().min(12);
                    steps.extend(room.elapsed.drain(..n));
                }
                true
            }
        });
        if guest {
            for dt in steps {
                unsafe { UPDATE_SIM_DETOUR.call(this, dt) }
            }
        } else {
            unsafe { UPDATE_SIM_DETOUR.call(this, elapsed) }
        }
    }
    #[detour(GET_SAVE_FILE_NAME_A)]
    unsafe extern "stdcall" fn save_dialog(arg: u32) -> bool {
        if OP.load(Ordering::Relaxed) == 1 {
            return unsafe { filename(arg, "Coop-Autosave.zoo") };
        }
        unsafe { GET_SAVE_FILE_NAME_A_DETOUR.call(arg) }
    }
    #[detour(GET_OPEN_FILE_NAME_A)]
    unsafe extern "stdcall" fn open_dialog(arg: u32) -> bool {
        if OP.load(Ordering::Relaxed) == 2 {
            return unsafe { filename(arg, "Coop-Visitor.zoo") };
        }
        if OP.load(Ordering::Relaxed) == 3 {
            return unsafe { filename(arg, "Coop-Host-Load.zoo") };
        }
        unsafe { GET_OPEN_FILE_NAME_A_DETOUR.call(arg) }
    }
    #[detour(UPDATE_UI)]
    unsafe extern "thiscall" fn update(this: u32, elapsed: i32) {
        unsafe { UPDATE_UI_DETOUR.call(this, elapsed) }
        if OP.load(Ordering::Relaxed) == 0 {
            super::tick()
        }
    }
}
pub fn init() {
    if let Err(e) = unsafe { game::init_detours() } {
        record(&format!("init failed: {:?}", e));
    } else {
        record("initialized");
    }
}
fn tick() {
    thread_local! {static NEXT:std::cell::Cell<Option<Instant>>=const{std::cell::Cell::new(None)};}
    let now = Instant::now();
    if NEXT.with(|n| {
        let prev = n.get();
        if prev.is_some_and(|t| t > now) {
            return true;
        }
        if prev.is_none() {
            record("game loop ready");
        }
        n.set(Some(now + Duration::from_millis(25)));
        false
    }) {
        return;
    }
    ROOM.with(|slot| {
        if let Ok(mut room) = slot.try_borrow_mut() {
            room.tick()
        }
    });
}
fn dir() -> std::path::PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}
fn word(addr: u32) -> u32 {
    unsafe { (addr as *const u32).read_unaligned() }
}
fn objects(offset: u32) -> Vec<u32> {
    let world = word(0x638040);
    if world == 0 {
        return vec![];
    }
    let (first, end) = (word(world + offset), word(world + offset + 4));
    if first == 0 || end < first || end - first > 400000 {
        return vec![];
    }
    (first..end)
        .step_by(4)
        .map(word)
        .filter(|p| *p != 0)
        .collect()
}
use std::{
    cell::RefCell,
    net::{IpAddr, SocketAddr, UdpSocket},
    sync::atomic::AtomicBool,
};
use ui::{edge, show, shown, text, write};
thread_local! {static ROOM:RefCell<Room>=RefCell::new(Room::default());}
static LARGE_ZOO_UNLIMITED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
static REPLAY: AtomicBool = AtomicBool::new(false);
fn active() -> bool {
    !shown(7100) && word(0x638040) != 0 && word(0x638068) != 0 && !objects(128).is_empty()
}
fn cash() -> f32 {
    f32::from_bits(word(word(0x638048) + 12))
}
fn local_ip() -> String {
    // UDP connect selects a route, no datagram is sent
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("192.0.2.1:80")?;
            Ok(s.local_addr()?.ip().to_string())
        })
        .unwrap_or_else(|_| "127.0.0.1".into())
}
fn code() -> String {
    use std::hash::{BuildHasher, RandomState};
    format!("{:08}", RandomState::new().hash_one(1u32) % 100000000)
}
#[derive(Default)]
struct Room {
    local_relay: Option<std::process::Child>,
    net: Option<net::Link>,
    host: bool,
    relay: bool,
    connected: bool,
    joined: bool,
    ready: bool,
    need_map: bool,
    awaiting_ack: Option<Instant>,
    reopening: bool,
    addr: String,
    pin: String,
    status: String,
    loaded: Option<Instant>,
    last_cash: Option<Instant>,
    count: u32,
    epoch: u32,
    elapsed: Vec<i32>,
    was_live: bool,
    terrain: Option<u64>,
    chat_history: std::collections::VecDeque<String>,
    last_build: String,
    build_tile: Option<(u32, u32)>,
    build_marker: Option<(u32, u32, u32)>,
    selecting: bool,
    files: Vec<std::path::PathBuf>,
    page: usize,
    selected: Option<std::path::PathBuf>,
}
impl Room {
    fn open(&mut self, host: bool) {
        if self.net.is_none() && (!self.was_live || shown(7100)) {
            self.selected = None;
            self.selecting = false;
            self.host = host;
            self.relay = false;
            self.addr = if host { local_ip() } else { String::new() };
            self.pin = if host { code() } else { String::new() };
            self.status = String::new();
        }
        show(29500, true);
        self.labels();
    }
    fn start_local_relay(&mut self) {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        match Command::new(dir().join("ZooRelay.exe"))
            .arg("--game-managed")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x08000000)
            .spawn()
        {
            Ok(child) => {
                self.local_relay = Some(child);
                write(29504, &local_ip());
                self.start();
                if self.net.is_none() {
                    self.end("Could not start local relay room");
                }
            }
            Err(_) => self.status("ZooRelay.exe is missing or could not start."),
        }
    }
    fn add_chat_message(&mut self, message: String) {
        if self.chat_history.len() == 3 {
            self.chat_history.pop_front();
        }
        self.chat_history.push_back(message);
        if shown(29500) {
            self.render_chat();
        }
    }
    fn render_chat(&self) {
        for (index, control) in [29507, 29518, 29519].into_iter().enumerate() {
            write(
                control,
                self.chat_history
                    .get(index)
                    .map(String::as_str)
                    .unwrap_or(""),
            );
        }
    }
    fn labels(&self) {
        show(29518, self.joined);
        show(29519, self.joined);
        show(29517, self.joined && self.build_tile.is_some());
        write(29517, "Go to Build");
        show(29516, self.host && self.relay && self.net.is_none());
        write(29516, "Start Relay Here");
        let live = self.net.is_some();
        let choose = !live && self.host && shown(7100);
        for key in 29531..29536 {
            show(key, false)
        }
        for key in 29503..=29508 {
            show(key, true)
        }
        show(29514, choose);
        show(29515, choose);
        show(29507, !choose);
        write(29514, "New Zoo");
        write(29515, "Load Saved Zoo");
        write(
            29502,
            if live {
                "Multiplayer"
            } else if self.host {
                "Create Session"
            } else {
                "Join Session"
            },
        );
        write(
            29503,
            if self.relay {
                "Relay address"
            } else if self.host {
                "Your LAN IP"
            } else {
                "Host address"
            },
        );
        write(29504, &self.addr);
        write(29505, "Room code");
        write(29506, &self.pin);
        write(
            29507,
            if self.status.is_empty() {
                if self.host {
                    "Host, then choose a freeform zoo or load a save."
                } else {
                    "Enter the address and room code from your host."
                }
            } else {
                &self.status
            },
        );
        write(
            29508,
            if self.joined {
                "Refresh reloads the host's latest zoo."
            } else {
                "Use a trusted LAN or private VPN."
            },
        );
        write(
            29509,
            if live {
                "Disconnect"
            } else if self.host {
                "Host"
            } else {
                "Join"
            },
        );
        write(
            29510,
            if live {
                "Refresh"
            } else if self.relay {
                "Relay"
            } else {
                "LAN"
            },
        );
        write(29511, "Back");
        write(
            29512,
            if self.relay {
                "Relay server   /   TCP 28743"
            } else {
                "Direct connection   /   TCP 28743"
            },
        );
        if choose {
            let chosen = self
                .selected
                .as_ref()
                .map(|p| short_name(p))
                .unwrap_or_else(|| "New freeform zoo".to_string());
            write(29508, &format!("Selected: {}", chosen));
            if !self.status.is_empty() {
                write(29512, &self.status)
            }
        }
        if self.joined {
            write(29502, "Multiplayer   /   Connected");
            write(29503, "Message");
            write(29504, "");
            write(29505, "Room code");
            write(29506, &self.pin);
            self.render_chat();
            show(29508, false);
            write(29512, &self.last_build);
            write(29513, "Send");
            show(29513, true);
        } else {
            show(29513, false)
        }
    }
    fn status(&mut self, msg: &str) {
        self.status = msg.to_string();
        record(msg);
        if shown(29500) && !self.joined {
            write(if shown(29507) { 29507 } else { 29512 }, msg)
        }
        write(29520, msg);
    }
    fn end(&mut self, msg: &str) {
        if let Some(mut child) = self.local_relay.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.net = None;
        self.connected = false;
        self.joined = false;
        self.terrain = None;
        self.ready = false;
        self.need_map = false;
        self.count = 0;
        self.awaiting_ack = None;
        self.loaded = None;
        self.reopening = false;
        self.elapsed.clear();
        self.chat_history.clear();
        self.last_build.clear();
        self.build_tile = None;
        self.build_marker = None;
        show(29517, false);
        self.status(msg);
        if shown(29500) {
            self.labels()
        } else {
            write(29520, "Co-op   /   Offline")
        }
    }
    fn start(&mut self) {
        self.addr = text(29504).trim().to_owned();
        self.pin = text(29506).trim().to_owned();
        if self.pin.len() != 8 || !self.pin.bytes().all(|c| c.is_ascii_digit()) {
            self.status("Enter an eight-digit room code.");
            return;
        }
        let Ok(ip) = self.addr.parse::<IpAddr>() else {
            self.status("Enter an IP address.");
            return;
        };
        let binding = if self.host && !self.relay {
            IpAddr::from([0, 0, 0, 0])
        } else {
            ip
        };
        if !self.host && !shown(7100) && !self.was_live {
            self.status("Join from the main menu");
            return;
        }
        self.was_live = true;
        self.net = Some(net::Link::start(
            self.host,
            self.relay,
            SocketAddr::new(binding, net::PORT),
            self.pin.clone(),
        ));
        self.status("Connecting...");
        self.labels()
    }
    fn lost_peer(&mut self, reason: &str) {
        let reopen = self.host && self.connected && active();
        let child = if reopen {
            self.local_relay.take()
        } else {
            None
        };
        self.end(reason);
        if reopen {
            self.local_relay = child;
            let Ok(ip) = self.addr.parse::<IpAddr>() else {
                return;
            };
            let bind = if self.relay {
                ip
            } else {
                IpAddr::from([0, 0, 0, 0])
            };
            self.reopening = true;
            self.net = Some(net::Link::start(
                true,
                self.relay,
                SocketAddr::new(bind, net::PORT),
                self.pin.clone(),
            ));
            self.status("Reopening room...");
            if shown(29500) {
                self.labels()
            }
        }
    }
    fn send(&mut self, p: Vec<u8>) {
        if self.net.as_ref().is_some_and(|n| n.tx.try_send(p).is_err()) {
            self.lost_peer("Connection interrupted");
        }
    }
    fn snapshot(&mut self) {
        self.need_map = false;
        let path = dir().join("Coop-Autosave.zoo");
        OP.store(1, Ordering::Relaxed);
        let result = unsafe { SAVE_GAME.original()() } as u8;
        OP.store(0, Ordering::Relaxed);
        if result == 0 {
            self.status("Save failed. Retry Refresh.");
            return;
        }
        if let Ok(data) = fs::read(path)
            && valid_save(&data)
        {
            self.elapsed.clear();
            self.epoch = self.epoch.wrapping_add(1);
            let mut packet = vec![b'M'];
            packet.extend(self.epoch.to_le_bytes());
            packet.extend(data);
            self.terrain = Some(terrain_signature());
            self.joined = true;
            self.ready = false;
            self.awaiting_ack = Some(Instant::now());
            self.status("Sharing zoo...");
            self.send(packet);
        } else {
            self.status("Could not share zoo")
        }
    }
    fn receive(&mut self, p: &[u8]) {
        if p.is_empty() {
            return;
        }
        match p[0] {
            b'H' if self.joined
                && (2..=39).contains(&p.len())
                && p[1..].iter().all(|b| b.is_ascii_graphic() || *b == 32) =>
            {
                let msg = String::from_utf8_lossy(&p[1..]);
                self.add_chat_message(format!("Friend: {}", msg));
                write(29521, "New chat");
            }
            b'M' if !self.host && p.len() > 50 && valid_save(&p[5..]) => {
                let path = dir().join("Coop-Visitor.zoo");
                if stage_save(&path, &p[5..]).is_err() {
                    self.end("Cannot write guest save");
                    return;
                }
                self.elapsed.clear();
                self.epoch = u32::from_le_bytes(p[1..5].try_into().unwrap());
                self.build_tile = None;
                self.build_marker = None;
                self.last_build.clear();
                show(29517, false);
                show(29500, false);
                if !load_session_zoo(2) {
                    self.end("Map failed to load");
                    return;
                }
                self.terrain = Some(terrain_signature());
                self.joined = true;
                self.ready = true;
                let mut ack = vec![b'K'];
                ack.extend(self.epoch.to_le_bytes());
                self.send(ack);
                if !self.connected {
                    return;
                }
                self.status("Co-op   /   Connected");
            }
            b'M' if !self.host => self.end("Host sent an invalid zoo save"),
            b'X' if !self.host && p.len() == 1 => self.status("Edit skipped during zoo refresh"),
            b'K' if self.host
                && self.awaiting_ack.is_some()
                && p[1..] == self.epoch.to_le_bytes() =>
            {
                self.awaiting_ack = None;
                self.ready = true;
                self.status("Co-op   /   Connected");
                if shown(29500) {
                    self.labels()
                }
            }
            b'R' if self.host => self.need_map = true,
            b'T' if !self.host && self.ready && p.len() <= 4097 && p.len() % 4 == 1 => {
                for v in p[1..].chunks_exact(4) {
                    let dt = i32::from_le_bytes(v.try_into().unwrap());
                    if (1..=5000).contains(&dt) {
                        if self.elapsed.len() >= 600 {
                            self.ready = false;
                            self.elapsed.clear();
                            self.status("Refreshing zoo...");
                            self.send(vec![b'R']);
                            break;
                        }
                        self.elapsed.push(dt)
                    }
                }
            }
            b'P' | b'D'
                if self.joined
                    && active()
                    && ((p[0] == b'P' && p.len() == 37) || (p[0] == b'D' && p.len() == 41)) =>
            {
                let fields: Vec<u32> = p[1..]
                    .chunks_exact(4)
                    .map(|v| u32::from_le_bytes(v.try_into().unwrap()))
                    .collect();
                // TCP orders guest edits before the guest's acknowledgement.
                // An edit from the immediately preceding map can therefore be
                // applied once and sent back on the new map's epoch.
                let crossed_refresh = self.host
                    && self.awaiting_ack.is_some()
                    && fields[0].wrapping_add(1) == self.epoch;
                if fields[0] != self.epoch && !crossed_refresh {
                    if self.host {
                        self.send(vec![b'X']);
                    }
                    return;
                }
                let success = if p[0] == b'P' {
                    let price = f32::from_bits(fields[7]);
                    (!self.host || price <= cash()) && place(&fields[1..])
                } else {
                    demolish(&fields[1..])
                };
                if success {
                    if crossed_refresh {
                        let mut replay = p.to_vec();
                        replay[1..5].copy_from_slice(&self.epoch.to_le_bytes());
                        self.send(replay);
                    }
                    self.count += 1;
                    let action = if p[0] == b'P' {
                        "built at"
                    } else {
                        "removed from"
                    };
                    self.build_tile = Some((fields[3] / 64, fields[4] / 64));
                    self.build_marker = (p[0] == b'P').then_some((fields[1], fields[3], fields[4]));
                    if let Some((class, x, y)) = self.build_marker {
                        highlight_remote_build(class, x, y);
                    }
                    if shown(29500) {
                        show(29517, true);
                    }
                    self.last_build = format!(
                        "Friend {} tile {}, {}",
                        action,
                        fields[3] / 64,
                        fields[4] / 64
                    );
                    if shown(29500) {
                        write(29512, &self.last_build);
                    }
                    self.status(&self.last_build.clone());
                } else {
                    record(&format!(
                        "Rejected remote {} at tile {}, {} (class {:#x})",
                        if p[0] == b'P' {
                            "placement"
                        } else {
                            "demolition"
                        },
                        fields[3] / 64,
                        fields[4] / 64,
                        fields[1]
                    ));
                    if self.host && p[0] == b'P' && fields[1] == 0x63034c {
                        let mut correction = p.to_vec();
                        correction[0] = b'F';
                        correction[1..5].copy_from_slice(&self.epoch.to_le_bytes());
                        let host_fence = fence_at_edge(fields[3], fields[4], fields[6]);
                        let authoritative_kind = host_fence.map_or(0, |e| kind_hash(word(e + 296)));
                        let authoritative_height = host_fence.map_or(0, |e| word(e + 284));
                        correction.extend(authoritative_kind.to_le_bytes());
                        correction.extend(authoritative_height.to_le_bytes());
                        self.status("Correcting one fence edge");
                        self.send(correction);
                        return;
                    }
                    self.status("Conflict   /   Refresh");
                    if self.host {
                        self.need_map = true
                    } else {
                        self.send(vec![b'R'])
                    }
                }
            }
            b'F' if !self.host && self.ready && active() && p.len() == 45 => {
                let fields: Vec<u32> = p[1..]
                    .chunks_exact(4)
                    .map(|v| u32::from_le_bytes(v.try_into().unwrap()))
                    .collect();
                if fields[0] == self.epoch {
                    if reconcile_fence(&fields[1..]) {
                        self.status("Fence edge corrected");
                    } else {
                        self.status("Fence correction needs a zoo refresh");
                        self.send(vec![b'R']);
                    }
                }
            }
            b'C' if !self.host && self.ready && active() && p.len() == 5 => {
                let budget = f32::from_le_bytes(p[1..5].try_into().unwrap());
                if budget.is_finite() && budget.abs() < 1e10 {
                    unsafe {
                        *((word(0x638048) + 12) as *mut f32) = budget;
                    }
                }
            }
            _ => {}
        }
    }
    fn replenish_large_zoo_budget(&self) {
        if (self.net.is_some() && !self.host) || shown(7100) {
            return;
        }
        let world = word(0x638040);
        let manager = word(0x638048);
        if world == 0 || manager == 0 || word(world + 52) != 233 || word(world + 56) != 233 {
            return;
        }
        if !LARGE_ZOO_UNLIMITED.get_or_init(|| dir().join("Coop-Unlimited-233x233.txt").is_file()) {
            return;
        }
        let budget = cash();
        if budget.is_finite() && budget < 1_000_000.0 {
            unsafe {
                *((manager + 12) as *mut f32) = 10_000_000.0;
            }
        }
    }
    fn tick(&mut self) {
        self.replenish_large_zoo_budget();
        if ui::element(29500) == 0 {
            return;
        }
        if self.selecting {
            self.browser_tick();
            return;
        }
        if !shown(29500) {
            if edge(29481) {
                self.open(true)
            } else if edge(29482) {
                self.open(false)
            } else if self.joined && edge(29521) {
                self.open(self.host);
                write(29521, "Chat");
            } else if edge(29520) {
                self.open(self.host)
            }
        } else if edge(29511) {
            show(29500, false)
        } else if edge(29514) {
            self.selected = None;
            self.status.clear();
            write(29508, "Selected: New freeform zoo");
            write(29512, "Click Host to choose the map.")
        } else if edge(29515) {
            self.browse();
            return;
        } else if self.joined && edge(29513) {
            let msg: String = text(29504)
                .chars()
                .filter(|c| c.is_ascii_graphic() || *c == ' ')
                .take(38)
                .collect();
            if !msg.trim().is_empty() {
                let mut p = vec![b'H'];
                p.extend(msg.as_bytes());
                self.send(p);
                self.add_chat_message(format!("You: {}", msg));
                write(29504, "")
            }
        } else if edge(29509) {
            if self.net.is_some() {
                self.end("Disconnected")
            } else {
                self.start()
            }
        } else if self.joined && edge(29517) {
            if let Some((x, y)) = self.build_tile {
                let world = word(0x638040);
                let view = word(0x638068);
                if active()
                    && world != 0
                    && view != 0
                    && word(view) == 0x631ccc
                    && word(view + 0x360) != 0
                    && x < word(world + 52)
                    && y < word(world + 56)
                {
                    unsafe {
                        openzt_detour::generated::ztmapview::SET_VIEW_CENTER.original()(
                            view, x as i32, y,
                        );
                    }
                    if let Some((class, x, y)) = self.build_marker {
                        highlight_remote_build(class, x, y);
                    }
                    show(29500, false);
                }
            }
        } else if self.host && self.relay && self.net.is_none() && edge(29516) {
            self.start_local_relay();
        } else if edge(29510) {
            if self.net.is_some() {
                if self.connected {
                    if self.host {
                        self.need_map = true
                    } else {
                        self.send(vec![b'R'])
                    }
                    show(29500, false);
                } else {
                    self.status("Waiting for the other player")
                }
            } else {
                self.relay = !self.relay;
                self.addr = if !self.relay && self.host {
                    local_ip()
                } else {
                    String::new()
                };
                self.labels()
            }
        }
        for _ in 0..32 {
            let Some(event) = self.net.as_ref().and_then(|n| n.rx.try_recv().ok()) else {
                break;
            };
            match event {
                net::Event::Waiting => {
                    if self.reopening {
                        self.reopening = false;
                        self.status("Waiting for rejoin");
                        continue;
                    }
                    if self.host {
                        show(29500, false);
                        if shown(7100) {
                            if let Some(path) = self.selected.as_ref() {
                                if !self.load_selected(path) {
                                    self.end("Cannot load save");
                                    self.open(true);
                                    write(29512, "Cannot load that save.");
                                    return;
                                }
                            } else {
                                show(39, true)
                            }
                        }
                        self.status("Co-op   /   Hosting")
                    }
                }
                net::Event::Connected => {
                    self.connected = true;
                    self.need_map = self.host;
                    self.status(if self.host {
                        "Guest joined"
                    } else {
                        "Waiting for host's zoo"
                    })
                }
                net::Event::Closed(msg) => self.lost_peer(&msg),
                net::Event::Packet(p) => self.receive(&p),
            }
        }
        if self
            .awaiting_ack
            .is_some_and(|t| t.elapsed() >= Duration::from_secs(30))
        {
            self.lost_peer("Map transfer timed out");
        }
        if self.connected && self.host && self.need_map && self.awaiting_ack.is_none() {
            if active() {
                if self.loaded.get_or_insert_with(Instant::now).elapsed()
                    > Duration::from_millis(850)
                {
                    self.snapshot();
                    self.loaded = None;
                }
            } else {
                self.loaded = None;
            }
        }
        if self.joined && shown(7100) {
            self.end("Zoo closed")
        }
        if self.ready && self.host && !self.elapsed.is_empty() {
            let mut packet = vec![b'T'];
            let n = self.elapsed.len().min(1024);
            for dt in self.elapsed.drain(..n) {
                packet.extend(dt.to_le_bytes())
            }
            self.send(packet);
        }
        if self.ready
            && self.host
            && self
                .last_cash
                .is_none_or(|t| t.elapsed() > Duration::from_secs(1))
            && active()
        {
            self.last_cash = Some(Instant::now());
            let mut p = vec![b'C'];
            p.extend(cash().to_le_bytes());
            self.send(p)
        }
        let hud = self.was_live && !shown(7100);
        let chat_visible = hud && self.ready;
        if chat_visible != shown(29521) {
            if chat_visible {
                write(29521, "Chat");
            }
            show(29521, chat_visible);
            show(29522, chat_visible);
        }
        if hud != shown(29520) {
            show(29520, hud)
        }
    }
}
fn valid_save(data: &[u8]) -> bool {
    data.len() >= 4096
        && data.len() < net::MAX - 5
        && data.starts_with(b"TZFB\x6a\0\0\0")
        && [16, 20]
            .iter()
            .all(|i| (1..=512).contains(&u32::from_le_bytes(data[*i..*i + 4].try_into().unwrap())))
}
fn allowed(class: u32) -> bool {
    matches!(
        class,
        0x63049c | 0x6303f4 | 0x6307e4 | 0x63034c | 0x630268 | 0x62e7d8 | 0x62e704 | 0x62e8ac
    )
}
fn kind_hash(kind: u32) -> u32 {
    let mut h = 2166136261u32;
    for off in [152, 164] {
        let ptr = word(kind + off);
        if ptr == 0 {
            continue;
        }
        for b in crate::util::get_string_from_memory(ptr).bytes().chain([0]) {
            h = (h ^ b as u32).wrapping_mul(16777619);
        }
    }
    h
}
pub fn capture(e: u32, cost: f32, flag: i32) {
    if REPLAY.load(Ordering::Relaxed) || OP.load(Ordering::Relaxed) != 0 {
        return;
    }
    ROOM.with(|slot| {
        let Ok(mut room) = slot.try_borrow_mut() else {
            return;
        };
        if !room.joined || e == 0 || !cost.is_finite() {
            return;
        }
        let t = word(e + 296);
        if t == 0 || !allowed(word(t)) {
            return;
        }
        let fields = [
            room.epoch,
            word(t),
            kind_hash(t),
            word(e + 276),
            word(e + 280),
            word(e + 284),
            word(e + 300) & 255,
            cost.to_bits(),
            flag as u32 & 255,
        ];

        let mut p = vec![b'P'];
        for v in fields {
            p.extend(v.to_le_bytes())
        }
        room.send(p)
    });
}
fn place(f: &[u32]) -> bool {
    let (class, key, pos, rotation, price, flag) = (
        f[0],
        f[1],
        [f[2], f[3], f[4]],
        f[5],
        f32::from_bits(f[6]),
        f[7],
    );
    let view = word(0x638068);
    let world = word(0x638040);
    if view == 0
        || world == 0
        || word(view) != 0x631ccc
        || !allowed(class)
        || !price.is_finite()
        || !(0.0..=10000000.).contains(&price)
        || rotation > 7
        || flag > 1
        || pos[0] / 64 >= word(world + 52)
        || pos[1] / 64 >= word(world + 56)
        || (pos[2] as i32).unsigned_abs() > 65536
    {
        return false;
    }
    let Some(kind) = objects(152)
        .into_iter()
        .find(|&t| word(t) == class && kind_hash(t) == key)
    else {
        return false;
    };
    if matches!(class, 0x63049c | 0x6307e4 | 0x63034c | 0x6303f4)
        && let Some(existing) = objects(128).into_iter().find(|&e| {
            word(e + 276) == pos[0]
                && word(e + 280) == pos[1]
                && word(e + 296) != 0
                && word(word(e + 296)) == class
                && (class != 0x63034c || word(e + 300) == rotation)
        })
    {
        if class == 0x63034c && word(existing + 296) == kind && word(existing + 284) == pos[2] {
            // The same fence edge is already present. Do not place it or pay again.
            return true;
        }
        record(&format!(
            "Placement blocked by another object at tile {}, {}",
            pos[0] / 64,
            pos[1] / 64
        ));
        return false;
    }
    REPLAY.store(true, Ordering::Relaxed);
    let ok = unsafe {
        let create: unsafe extern "thiscall" fn(u32) -> u32 =
            std::mem::transmute(word(class + 0x5c));
        let entity = create(kind);
        if entity != 0 {
            *((entity + 300) as *mut u32) = rotation;
            openzt_detour::generated::bfentity::SET_WORLD_POS.original()(
                entity,
                pos.as_ptr() as u32,
            );
            openzt_detour::generated::ztmapview::PLACE_ENTITY_ON_MAP_1.original()(
                view,
                entity,
                price,
                flag as i32,
            ) != 0
        } else {
            false
        }
    };
    REPLAY.store(false, Ordering::Relaxed);

    ok
}

fn demolish(f: &[u32]) -> bool {
    let view = word(0x638068);
    let cost = f32::from_bits(f[5]);
    if view == 0
        || word(view) != 0x631ccc
        || !matches!(f[0], 0x63049c | 0x6303f4 | 0x6307e4 | 0x63034c)
        || !cost.is_finite()
        || cost.abs() > 1e7
        || f[6..].iter().any(|i| *i > 1)
    {
        return false;
    }
    let found = objects(128).into_iter().find(|&e| {
        let t = word(e + 296);
        t != 0
            && word(e + 276) == f[2]
            && word(e + 280) == f[3]
            && word(t) == f[0]
            && kind_hash(t) == f[1]
            && (f[0] != 0x63034c || word(e + 300) == f[4])
    });
    let Some(e) = found else { return true };
    REPLAY.store(true, Ordering::Relaxed);
    unsafe {
        openzt_detour::generated::ztmapview::REMOVE_ENTITY_FROM_MAP_1.original()(
            view, e, cost, f[6] as i8, f[7], f[8] as i8,
        )
    }
    REPLAY.store(false, Ordering::Relaxed);
    true
}

// Compare heights and terrain type handles only within this process.
// Opening the construction palette also calls COMMIT_TERRAFORM.
fn terrain_signature() -> u64 {
    let world = word(0x638040);
    if world == 0 {
        return 0;
    }
    let count = word(world + 52).saturating_mul(word(world + 56));
    let tiles = word(world + 64);
    if tiles == 0 || count > 262144 {
        return 0;
    }
    let mut h = 0xcbf29ce484222325u64;
    for i in 0..count {
        let tile = tiles + i * 140;
        for off in [60, 76] {
            h = (h ^ word(tile + off) as u64).wrapping_mul(1099511628211);
        }
    }
    h
}

fn short_name(p: &std::path::Path) -> String {
    let n = p.file_stem().unwrap_or_default().to_string_lossy();
    let mut s: String = n
        .chars()
        .map(|ch| {
            if ch.is_ascii_graphic() || ch == ' ' {
                ch
            } else {
                '?'
            }
        })
        .take(42)
        .collect();
    if n.len() > 42 {
        s.push_str("...")
    }
    s
}
impl Room {
    fn browse(&mut self) {
        self.selecting = true;
        self.addr = text(29504);
        self.pin = text(29506);
        self.page = 0;
        self.files.clear();
        let mut roots = vec![dir()];
        if let Ok(cwd) = std::env::current_dir() {
            roots.push(cwd)
        }
        for r in roots.clone() {
            for sub in [
                "Saves",
                "Saved Games",
                "Save Games",
                "Save",
                "SavedGames",
                "Zoo Games",
            ] {
                roots.push(r.join(sub))
            }
        }
        for var in ["USERPROFILE", "OneDrive"] {
            if let Some(base) = std::env::var_os(var) {
                for sub in [
                    "Documents/Zoo Tycoon",
                    "Documents/My Games/Zoo Tycoon",
                    "Saved Games/Zoo Tycoon",
                    "Documents",
                ] {
                    roots.push(std::path::PathBuf::from(&base).join(sub));
                }
            }
        }
        for root in roots {
            if let Ok(entries) = std::fs::read_dir(root) {
                for e in entries.flatten() {
                    let path = e.path();
                    if !path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("zoo"))
                    {
                        continue;
                    }
                    if path.file_name().is_some_and(|s| {
                        s.to_string_lossy()
                            .to_ascii_lowercase()
                            .starts_with("coop-")
                    }) {
                        continue;
                    }
                    if !e.file_type().is_ok_and(|t| t.is_file()) || self.files.contains(&path) {
                        continue;
                    }
                    self.files.push(path)
                }
            }
        }
        self.files.sort_by_cached_key(|p| {
            std::cmp::Reverse(p.metadata().ok().and_then(|m| m.modified().ok()))
        });
        self.page_labels()
    }
    fn page_labels(&self) {
        for key in 29503..=29508 {
            show(key, false)
        }
        for key in 29513..=29519 {
            show(key, false)
        }
        write(29502, "Load Saved Zoo");
        for i in 0..5 {
            let key = 29531 + i as i32;
            let file = self.files.get(self.page * 5 + i);
            show(key, file.is_some());
            if let Some(p) = file {
                write(key, &short_name(p))
            }
        }
        write(29509, "Previous");
        write(29510, "Next");
        write(29511, "Back");
        if self.files.is_empty() {
            write(29512, "Place a .zoo save beside zoo.exe.")
        } else {
            write(
                29512,
                &format!(
                    "Select a zoo    /    Page {} of {}",
                    self.page + 1,
                    self.files.len().div_ceil(5)
                ),
            )
        }
    }
    fn browser_tick(&mut self) {
        if !shown(29500) {
            self.selecting = false;
            return;
        }
        if edge(29511) {
            self.selecting = false;
            self.labels();
            return;
        }
        if edge(29509) {
            self.page = self.page.saturating_sub(1);
            self.page_labels()
        }
        if edge(29510) && (self.page + 1) * 5 < self.files.len() {
            self.page += 1;
            self.page_labels()
        }
        for i in 0..5 {
            if edge(29531 + i as i32)
                && let Some(p) = self.files.get(self.page * 5 + i)
            {
                self.selected = Some(p.clone());
                self.selecting = false;
                self.status = "Click Host to open this zoo.".to_string();
                self.labels();
                return;
            }
        }
    }
    fn load_selected(&self, p: &std::path::Path) -> bool {
        if !p.metadata().is_ok_and(|m| m.len() < net::MAX as u64) {
            return false;
        }
        let Ok(bytes) = fs::read(p) else { return false };
        if !valid_save(&bytes) {
            return false;
        }
        if stage_save(&dir().join("Coop-Host-Load.zoo"), &bytes).is_err() {
            return false;
        }
        load_session_zoo(3)
    }
}

fn stage_save(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    let temp = path.with_extension("zoo.partial");
    let mut file = fs::File::create(&temp)?;
    file.write_all(data)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, path)
}

// Find the current entity on demand so a deletion or reload cannot leave us
// with a stored pointer into the old zoo.
fn highlight_remote_build(class: u32, x: u32, y: u32) {
    let view = word(0x638068);
    if view == 0 || word(view) != 0x631ccc {
        return;
    }
    let entity = objects(128).into_iter().rev().find(|&e| {
        let kind = word(e + 296);
        kind != 0 && word(kind) == class && word(e + 276) == x && word(e + 280) == y
    });
    if let Some(entity) = entity {
        // Leave the current mouse highlight in place while the player builds.
        if word(view + 0x434) == 0 {
            unsafe {
                openzt_detour::generated::ztmapview::SET_HIGHLIGHTED_ENTITY.original()(
                    view, entity,
                );
            }
        }
    }
}

fn fence_at_edge(x: u32, y: u32, rotation: u32) -> Option<u32> {
    objects(128).into_iter().find(|&entity| {
        let kind = word(entity + 296);
        kind != 0
            && word(kind) == 0x63034c
            && word(entity + 276) == x
            && word(entity + 280) == y
            && word(entity + 300) == rotation
    })
}

fn reconcile_fence(fields: &[u32]) -> bool {
    let [
        class,
        requested,
        x,
        y,
        _,
        rotation,
        _,
        _,
        authoritative,
        height,
    ] = *fields
    else {
        return false;
    };
    if class != 0x63034c || rotation > 7 {
        return false;
    }
    if let Some(entity) = fence_at_edge(x, y, rotation) {
        let current = kind_hash(word(entity + 296));
        if authoritative != 0 && current == authoritative && word(entity + 284) == height {
            return true;
        }
        // Preserve a newer local action. Fall back to the host map when the
        // fence has changed again since the rejected placement.
        if current != requested {
            return false;
        }
        if !demolish(&[class, requested, x, y, rotation, 0, 1, 1, 0])
            || fence_at_edge(x, y, rotation).is_some()
        {
            return false;
        }
    }
    authoritative == 0 || place(&[class, authoritative, x, y, height, rotation, 0, 0])
}

// Small framed protocol for a private network. No scripts or filenames cross the wire.
use std::{
    io::{self, Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
    time::Duration,
};
pub const PORT: u16 = 28743;
pub const MAX: usize = 16 * 1024 * 1024;
pub enum Event {
    Packet(Vec<u8>),
    Connected,
    Closed(String),
    Waiting,
}
pub struct Link {
    pub rx: Receiver<Event>,
    pub tx: SyncSender<Vec<u8>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}

fn send(s: &mut TcpStream, p: &[u8]) -> io::Result<()> {
    if p.is_empty() || p.len() > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    s.write_all(&(p.len() as u32).to_be_bytes())?;
    s.write_all(p)
}
fn recv(s: &mut TcpStream, max: usize) -> io::Result<Vec<u8>> {
    let mut len = [0u8; 4];
    s.read_exact(&mut len)?;
    let n = u32::from_be_bytes(len) as usize;
    if n == 0 || n > max {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut p = vec![0; n];
    s.read_exact(&mut p)?;
    Ok(p)
}
fn setup(s: &TcpStream) -> io::Result<()> {
    s.set_nonblocking(false)?;
    s.set_nodelay(true)?;
    s.set_read_timeout(Some(Duration::from_secs(6)))?;
    s.set_write_timeout(Some(Duration::from_secs(10)))
}
impl Link {
    pub fn start(host: bool, relay: bool, addr: SocketAddr, code: String) -> Self {
        let (events, rx) = mpsc::sync_channel(24);
        let (tx, out) = mpsc::sync_channel::<Vec<u8>>(1024);
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        thread::spawn(move || {
            let run = || -> io::Result<()> {
                let token = format!("ZTC5 {}", code);
                let mut stream = if host && !relay {
                    let listener = TcpListener::bind(addr)?;
                    listener.set_nonblocking(true)?;
                    let _ = events.send(Event::Waiting);
                    loop {
                        if done.load(Ordering::Acquire) {
                            return Ok(());
                        }
                        match listener.accept() {
                            Ok((mut s, _)) => {
                                setup(&s)?;
                                if recv(&mut s, 64).is_ok_and(|p| p == token.as_bytes()) {
                                    send(&mut s, b"ZTC5 OK")?;
                                    break s;
                                }
                            }
                            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                                thread::sleep(Duration::from_millis(80))
                            }
                            Err(e) => return Err(e),
                        }
                    }
                } else {
                    let deadline = std::time::Instant::now() + Duration::from_secs(8);
                    let mut s = loop {
                        match TcpStream::connect_timeout(&addr, Duration::from_secs(2)) {
                            Ok(stream) => break stream,
                            Err(err)
                                if !host
                                    || !relay
                                    || done.load(Ordering::Acquire)
                                    || err.kind() != io::ErrorKind::ConnectionRefused
                                    || std::time::Instant::now() >= deadline =>
                            {
                                return Err(err);
                            }
                            Err(_) => thread::sleep(Duration::from_millis(150)),
                        }
                    };
                    setup(&s)?;
                    if relay {
                        send(
                            &mut s,
                            format!("{} {}", if host { "HOST" } else { "JOIN" }, code).as_bytes(),
                        )?;
                        if host {
                            let _ = events.send(Event::Waiting);
                        }
                        if host {
                            s.set_read_timeout(Some(Duration::from_millis(500)))?;
                            let mut buf = [0u8; 1];
                            while !done.load(Ordering::Acquire) {
                                match s.peek(&mut buf) {
                                    Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                                    Ok(_) => break,
                                    Err(e)
                                        if matches!(
                                            e.kind(),
                                            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                                        ) =>
                                    {
                                        continue;
                                    }
                                    Err(e) => return Err(e),
                                }
                            }
                            if done.load(Ordering::Acquire) {
                                return Ok(());
                            }
                            setup(&s)?;
                        }
                    }
                    if host {
                        if recv(&mut s, 64)? != token.as_bytes() {
                            return Err(io::ErrorKind::PermissionDenied.into());
                        }
                        send(&mut s, b"ZTC5 OK")?;
                    } else {
                        send(&mut s, token.as_bytes())?;
                        if recv(&mut s, 64)? != b"ZTC5 OK" {
                            return Err(io::ErrorKind::PermissionDenied.into());
                        }
                    }
                    s
                };
                stream.set_read_timeout(Some(Duration::from_secs(30)))?;
                let mut reader = stream.try_clone()?;
                let input = events.clone();
                let closed = done.clone();
                let _ = events.send(Event::Connected);
                thread::spawn(move || {
                    while let Ok(p) = recv(&mut reader, if host { 256 } else { MAX }) {
                        if p != b"." && input.send(Event::Packet(p)).is_err() {
                            break;
                        }
                    }
                    closed.store(true, Ordering::Release);
                    let _ = reader.shutdown(Shutdown::Both);
                });
                while !done.load(Ordering::Acquire) {
                    match out.recv_timeout(Duration::from_secs(2)) {
                        Ok(p) => send(&mut stream, &p)?,
                        Err(mpsc::RecvTimeoutError::Timeout) => send(&mut stream, b".")?,
                        Err(_) => break,
                    }
                }
                let _ = stream.shutdown(Shutdown::Both);
                Ok(())
            };
            let result = run();
            let message = match result {
                Ok(()) => "Session ended",
                Err(_) if done.load(Ordering::Acquire) => "Other player disconnected",
                Err(e) if e.kind() == io::ErrorKind::AddrInUse => "Port 28743 already in use",
                Err(e) => {
                    super::record(&format!("transport: {}", e));
                    "Check address, code and connection"
                }
            };
            let _ = events.send(Event::Closed(message.into()));
        });
        Self { rx, tx, stop }
    }
}

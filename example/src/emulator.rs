//! A Candela bar played by this computer, over real datagrams on the loopback interface.
//!
//! It follows `PROTOCOL.md` and not the driver, and it records what the *hardware* went through. Tests ask it who
//! still holds the light instead of believing what the driver returned.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::protocol::{FRAME_BUFFERS, LEASE_MS, Message, Packet};

/// The requests a fault can be limited to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Search,
    Open,
    Frame,
    Power,
    Keep,
    Close,
}

/// How the bar is and behaves; tests change it at any time.
#[derive(Debug, Clone, PartialEq)]
pub struct Behavior {
    pub points: u16,
    pub rate: u8,
    pub on: bool,
    /// Without power it hears nothing, and forgets its session.
    pub unplugged: bool,
    /// Another program has a session.
    pub busy: bool,
    /// Requests that get lost on the way to the bar.
    pub lost: Vec<Request>,
    /// Requests it carries out, but whose answers get lost.
    pub unanswered: Vec<Request>,
    /// How long OPEN is on its way.
    pub open_delay: Duration,
    /// How long one frame occupies a buffer.
    pub frame_time: Duration,
}

impl Default for Behavior {
    fn default() -> Self {
        Self {
            points: 5,
            rate: 40,
            on: true,
            unplugged: false,
            busy: false,
            lost: Vec::new(),
            unanswered: Vec::new(),
            open_delay: Duration::ZERO,
            frame_time: Duration::ZERO,
        }
    }
}

/// What the bar went through.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    /// Every picture it showed, as red, green and blue, with the time.
    pub shown: Vec<(Instant, Vec<[u8; 3]>)>,
    /// Frames that found no free buffer or had the wrong length.
    pub wasted: u32,
    pub power_commands: Vec<bool>,
    pub opened: u32,
    /// The running session.
    pub session: Option<u32>,
    /// Sessions that ended because the client fell silent, not because it said goodbye.
    pub expired: u32,
}

#[derive(Debug)]
struct State {
    behavior: Behavior,
    seen: Seen,
    heard: Instant,
    closed: HashMap<u32, Instant>,
}

/// The running bar; it stops when this is dropped.
#[derive(Debug)]
pub struct Emulator {
    address: SocketAddr,
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Emulator {
    /// A bar on a free loopback port.
    pub fn start(serial: &str, behavior: Behavior) -> io::Result<Self> {
        Self::listen("127.0.0.1:0", serial, behavior)
    }

    pub fn listen(address: &str, serial: &str, behavior: Behavior) -> io::Result<Self> {
        let socket = UdpSocket::bind(address)?;
        socket.set_read_timeout(Some(Duration::from_millis(2)))?;
        let state = State { behavior, seen: Seen::default(), heard: Instant::now(), closed: HashMap::new() };
        let (state, stop) = (Arc::new(Mutex::new(state)), Arc::new(AtomicBool::new(false)));
        let bar = Bar {
            socket: socket.try_clone()?,
            serial: serial.to_owned(),
            state: Arc::clone(&state),
            delayed: VecDeque::new(),
            buffers: VecDeque::new(),
        };
        let thread = std::thread::spawn({
            let stop = Arc::clone(&stop);
            move || bar.run(&stop)
        });
        Ok(Self { address: socket.local_addr()?, state, stop, thread: Some(thread) })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn change(&self, change: impl FnOnce(&mut Behavior)) {
        change(&mut lock(&self.state).behavior);
    }

    pub fn seen(&self) -> Seen {
        lock(&self.state).seen.clone()
    }

    pub fn behavior(&self) -> Behavior {
        lock(&self.state).behavior.clone()
    }

    /// The picture on the light.
    pub fn picture(&self) -> Option<Vec<[u8; 3]>> {
        lock(&self.state).seen.shown.last().map(|(_, colors)| colors.clone())
    }
}

impl Drop for Emulator {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ended = thread.join();
        }
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct Bar {
    socket: UdpSocket,
    serial: String,
    state: Arc<Mutex<State>>,
    /// OPEN packets still on their way.
    delayed: VecDeque<(Instant, Packet, SocketAddr)>,
    /// Frames being shown, with the time when each is done.
    buffers: VecDeque<(Instant, Packet, SocketAddr)>,
}

impl Bar {
    fn run(mut self, stop: &AtomicBool) {
        let mut buffer = [0; 1500];
        while !stop.load(Ordering::Relaxed) {
            if let Ok((length, client)) = self.socket.recv_from(&mut buffer)
                && let Some(packet) = Packet::decode(&buffer[..length])
            {
                let delay = lock(&self.state).behavior.open_delay;
                if packet.message == Message::Open && !delay.is_zero() {
                    self.delayed.push_back((Instant::now() + delay, packet, client));
                } else {
                    self.handle(packet, client);
                }
            }
            while self.delayed.front().is_some_and(|(due, ..)| *due <= Instant::now()) {
                let (_, packet, client) = self.delayed.pop_front().expect("checked above");
                self.handle(packet, client);
            }
            while self.buffers.front().is_some_and(|(done, ..)| *done <= Instant::now()) {
                let (_, packet, client) = self.buffers.pop_front().expect("checked above");
                self.show(packet, client);
            }
            let mut state = lock(&self.state);
            let silent = state.heard.elapsed() > Duration::from_millis(LEASE_MS);
            if state.behavior.unplugged || silent {
                let session = state.seen.session.take();
                state.seen.expired += u32::from(session.is_some() && silent && !state.behavior.unplugged);
            }
        }
    }

    fn answer(&self, request: Request, packet: &Packet, message: Message, client: SocketAddr) {
        if !lock(&self.state).behavior.unanswered.contains(&request) {
            let bytes = Packet::new(packet.token, packet.sequence, message).encode();
            let _unreliable = self.socket.send_to(&bytes, client);
        }
    }

    fn handle(&mut self, packet: Packet, client: SocketAddr) {
        let request = match packet.message {
            Message::Search => Request::Search,
            Message::Open => Request::Open,
            Message::Frame(_) => Request::Frame,
            Message::Power(_) => Request::Power,
            Message::Keep => Request::Keep,
            Message::Close => Request::Close,
            _ => return,
        };
        let mut state = lock(&self.state);
        if state.behavior.unplugged || state.behavior.lost.contains(&request) {
            return;
        }
        let ours = state.seen.session == Some(packet.token);
        if ours {
            state.heard = Instant::now();
        }
        let points = state.behavior.points;
        let answer = match &packet.message {
            Message::Search => Message::Here { serial: self.serial.clone(), points },
            Message::Open => {
                if state.closed.get(&packet.token).is_some_and(|closed| closed.elapsed() < Duration::from_secs(10)) {
                    return; // Rule 3
                }
                if state.behavior.busy || (state.seen.session.is_some() && !ours) {
                    Message::Busy
                } else {
                    state.seen.opened += u32::from(!ours);
                    state.seen.session = Some(packet.token);
                    state.heard = Instant::now();
                    Message::Opened { points, rate: state.behavior.rate, on: state.behavior.on }
                }
            }
            Message::Close => {
                if ours {
                    state.seen.session = None;
                }
                state.closed.insert(packet.token, Instant::now());
                Message::Closed
            }
            _ if !ours => return,
            Message::Frame(colors) => {
                if colors.len() != 3 * usize::from(points) || self.buffers.len() >= FRAME_BUFFERS {
                    state.seen.wasted += 1;
                    return;
                }
                let start = self.buffers.back().map_or_else(Instant::now, |(done, ..)| *done);
                let done = start + state.behavior.frame_time;
                drop(state);
                self.buffers.push_back((done, packet, client));
                return;
            }
            Message::Power(on) => {
                state.behavior.on = *on;
                state.seen.power_commands.push(*on);
                Message::State { points, on: *on }
            }
            _ => Message::State { points, on: state.behavior.on },
        };
        drop(state);
        self.answer(request, &packet, answer, client);
    }

    fn show(&self, packet: Packet, client: SocketAddr) {
        if let Message::Frame(wire) = &packet.message {
            let colors = wire.chunks_exact(3).map(|color| [color[1], color[0], color[2]]).collect();
            lock(&self.state).seen.shown.push((Instant::now(), colors));
            let free = u8::try_from(FRAME_BUFFERS - self.buffers.len()).unwrap_or(0);
            self.answer(Request::Frame, &packet, Message::Taken { free }, client);
        }
    }
}

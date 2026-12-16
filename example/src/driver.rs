//! The driver: everything ScreenGlow needs to know about Candela bars.
//!
//! In the source tree of ScreenGlow this file and `protocol.rs` live in `crates/screenglow-devices/src/candela/`, and
//! `screenglow_devices` below becomes `crate`. Nothing else changes.

use std::collections::HashMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use screenglow_core::color::Rgb8;
use screenglow_core::model::{DeviceId, DriverId, Transport};
use screenglow_devices::{
    BoxFuture, ConnectionHealth, DeviceCandidate, DeviceCapabilities, DeviceConnection, DeviceDriver, DeviceError,
    DriverInfo, Endpoint, FrameOutcome, HealthSignal, PowerControl,
};
use tokio::net::UdpSocket;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep, timeout};

use crate::protocol::{FRAME_BUFFERS, LEASE_MS, Message, OWN_PROGRAM_MS, PORT, Packet, wire_colors};

/// Stored in configurations; never rename it.
pub const DRIVER_ID: &str = "candela";
pub const TRANSPORT: &str = "udp";

/// Waiting for one answer, and how often a question is asked before the bar counts as silent.
const ANSWER: Duration = Duration::from_millis(150);
const ATTEMPTS: usize = 4;
/// Looking for a bar before connecting, and for all bars during a search.
const LOCATE: Duration = Duration::from_millis(900);
const SEARCH: Duration = Duration::from_secs(2);
/// Questions that keep the session alive, and the silence that means the bar is gone.
const KEEP: Duration = Duration::from_millis(500);
const SILENCE: Duration = Duration::from_secs(2);
/// The lease of the bar, and room for a datagram that was still on its way.
const FORGOTTEN: Duration = Duration::from_millis(LEASE_MS + 1000);
/// A frame without an answer frees its buffer after this time: the answer may be lost. Much longer than two
/// frames can take, or a slow bar would look like a lossy network and get frames it has no room for.
const FRAME_ANSWER: Duration = Duration::from_secs(1);

/// A session the bar may still keep for us.
#[derive(Debug, Clone, Copy)]
struct Hold {
    bar: SocketAddr,
    token: u32,
    last_sent: Instant,
}

/// Every session that is not known to have ended, by serial number.
///
/// It belongs to the driver and not to the connection, because it must survive a dropped future: OPEN may
/// reach the bar although nobody waits for the answer any more.
type Holds = Arc<Mutex<HashMap<String, Hold>>>;

fn lock(holds: &Holds) -> MutexGuard<'_, HashMap<String, Hold>> {
    // The driver must stay usable after a panic elsewhere, and the map is never left half changed.
    holds.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[derive(Debug)]
pub struct CandelaDriver {
    /// Where searches go: the broadcast address, or the emulators of a test.
    targets: Vec<SocketAddr>,
    holds: Holds,
}

impl Default for CandelaDriver {
    fn default() -> Self {
        Self::searching(vec![(Ipv4Addr::BROADCAST, PORT).into()])
    }
}

impl CandelaDriver {
    /// A driver that searches at these addresses only.
    pub fn searching(targets: Vec<SocketAddr>) -> Self {
        Self { targets, holds: Holds::default() }
    }
}

/// The canonical serial number behind an identity. Candela prints serial numbers in capitals; people type them
/// as they like.
fn serial(device: &DeviceId) -> Result<String, DeviceError> {
    let text = device.value.trim().to_ascii_uppercase();
    if device.transport.as_str() != TRANSPORT {
        return Err(DeviceError::Configuration("A Candela bar uses the transport udp".into()));
    }
    if text.len() != 8 || !text.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(DeviceError::Configuration("Enter the 8 characters of the serial number on the bar".into()));
    }
    Ok(text)
}

fn token() -> u32 {
    // Unique enough for the bars of one home: the hasher is seeded by the operating system.
    use std::hash::{BuildHasher, RandomState};
    let [a, b, c, d, ..] = RandomState::new().hash_one(std::process::id()).to_be_bytes();
    u32::from_be_bytes([a, b, c, d]).max(1)
}

async fn socket() -> io::Result<UdpSocket> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
    socket.set_broadcast(true)?;
    Ok(socket)
}

fn unreachable(error: &io::Error) -> DeviceError {
    DeviceError::Unavailable(format!("The network is not available: {error}"))
}

/// The next valid packet. Errors of earlier sends (a closed port) arrive here on some systems and mean nothing.
async fn receive(socket: &UdpSocket) -> (Packet, SocketAddr) {
    let mut buffer = [0; 1500];
    loop {
        match socket.recv_from(&mut buffer).await {
            Ok((length, sender)) => {
                if let Some(packet) = Packet::decode(&buffer[..length]) {
                    return (packet, sender);
                }
            }
            Err(_) => sleep(Duration::from_millis(5)).await,
        }
    }
}

impl CandelaDriver {
    /// Searches until `found` is satisfied or the time is over. Everything it started is the socket, which
    /// closes when the future is dropped.
    async fn search(&self, time: Duration, mut found: impl FnMut(&str, u16, SocketAddr) -> bool) -> io::Result<()> {
        let socket = socket().await?;
        let end = Instant::now() + time;
        let mut reached = Err(io::ErrorKind::NetworkUnreachable.into());
        while Instant::now() < end {
            for target in &self.targets {
                let sent = socket.send_to(&Packet::new(0, 0, Message::Search).encode(), target).await;
                // One working target is enough.
                reached = reached.or(sent.map(|_| ()));
            }
            reached.as_ref().map_err(|error| io::Error::from(error.kind()))?;
            let pause = Instant::now() + LOCATE / 3;
            while let Ok((packet, sender)) = timeout(pause.min(end) - Instant::now(), receive(&socket)).await {
                if let Message::Here { serial, points } = packet.message
                    && found(&serial, points, sender)
                {
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    async fn open(&self, device: &DeviceId, located: &(dyn Fn() + Send + Sync)) -> Result<Bar, DeviceError> {
        let serial = serial(device)?;
        let mut address = None;
        let search =
            self.search(LOCATE, |found, _, sender| (found == serial).then(|| address = Some(sender)).is_some());
        search.await.map_err(|error| unreachable(&error))?;
        let bar = address.ok_or_else(|| DeviceError::Unavailable("The bar does not answer".into()))?;
        located();

        let socket = Arc::new(socket().await.map_err(|error| unreachable(&error))?);
        let token = token();
        for _ in 0..ATTEMPTS {
            // Remembered before it is sent: from here on the bar may hold a session for us.
            lock(&self.holds).insert(serial.clone(), Hold { bar, token, last_sent: Instant::now() });
            let packet = Packet::new(token, 0, Message::Open).encode();
            socket.send_to(&packet, bar).await.map_err(|error| DeviceError::Connect(error.to_string()))?;
            let answer = timeout(ANSWER, async {
                loop {
                    let (packet, _) = receive(&socket).await;
                    if packet.token == token {
                        break packet.message;
                    }
                }
            });
            match answer.await {
                Ok(Message::Opened { points, rate, on }) => {
                    let known = Known { points, on, answered: None, taken: 0 };
                    return Ok(Bar::new(socket, bar, token, serial, rate, known, Arc::clone(&self.holds)));
                }
                // An explicit answer of the bar: it holds no session of ours. `release` finds that out again.
                Ok(Message::Busy) => return Err(DeviceError::Unavailable("Another program uses the bar".into())),
                Ok(_) | Err(_) => {}
            }
        }
        Err(DeviceError::Connect("The bar does not open a session".into()))
    }
}

/// Ends the session that may exist for this bar. `Ok` only if the bar confirmed it, or must have ended it.
async fn end_session(holds: &Holds, serial: &str) -> Result<(), DeviceError> {
    let Some(hold) = lock(holds).get(serial).copied() else {
        return Ok(()); // No OPEN was ever sent, or its end is already confirmed.
    };
    if let Ok(socket) = socket().await {
        for _ in 0..ATTEMPTS {
            let _unreliable = socket.send_to(&Packet::new(hold.token, 0, Message::Close).encode(), hold.bar).await;
            let closed = timeout(ANSWER, async {
                loop {
                    let (packet, _) = receive(&socket).await;
                    if packet.token == hold.token && packet.message == Message::Closed {
                        break;
                    }
                }
            });
            if closed.await.is_ok() {
                lock(holds).remove(serial);
                return Ok(());
            }
        }
    }
    // Silence confirms nothing by itself. But the protocol promises that the bar ends a session without packets
    // after 3 seconds, and CLOSE opens none. So time is knowledge here, counted from our last packet.
    if hold.last_sent.elapsed() > FORGOTTEN {
        lock(holds).remove(serial);
        return Ok(());
    }
    Err(DeviceError::Communication("The bar has not confirmed the end of its session".into()))
}

impl DeviceDriver for CandelaDriver {
    fn info(&self) -> DriverInfo {
        DriverInfo {
            id: DriverId::new(DRIVER_ID),
            name: "Candela",
            hardware: "Candela light bars in the local network (fictional)",
            discovery_hint: None,
        }
    }

    fn endpoint(&self, device: &DeviceId) -> Result<Endpoint, DeviceError> {
        // The serial number names the hardware, the address of today does not. Another driver that reaches
        // Candela bars would have to use the same namespace and spelling.
        Ok(Endpoint::new("candela-serial", serial(device)?))
    }

    fn connect<'a>(
        &'a self,
        device: &'a DeviceId,
        found: &'a (dyn Fn() + Send + Sync),
    ) -> BoxFuture<'a, Result<Box<dyn DeviceConnection>, DeviceError>> {
        Box::pin(async move { Ok(Box::new(self.open(device, found).await?) as Box<dyn DeviceConnection>) })
    }

    fn release<'a>(&'a self, device: &'a DeviceId) -> BoxFuture<'a, Result<(), DeviceError>> {
        Box::pin(async move { end_session(&self.holds, &serial(device)?).await })
    }

    fn discover(&self, duration: Duration) -> Option<BoxFuture<'_, Result<Vec<DeviceCandidate>, DeviceError>>> {
        Some(Box::pin(async move {
            let mut bars: Vec<DeviceCandidate> = Vec::new();
            let search = self.search(duration.min(SEARCH), |serial, points, _| {
                // A bar answers every question, and on every network interface.
                if bars.iter().all(|bar| bar.device.value != serial) {
                    bars.push(DeviceCandidate {
                        device: DeviceId::for_driver(
                            DriverId::new(DRIVER_ID),
                            Transport::Other(TRANSPORT.into()),
                            serial,
                        ),
                        name: format!("Candela {serial}"),
                        points: Some(points),
                        signal: None,
                    });
                }
                false
            });
            search.await.map_err(|error| unreachable(&error))?;
            bars.sort_by(|a, b| a.device.value.cmp(&b.device.value));
            Ok(bars)
        }))
    }
}

/// What the bar reported last.
#[derive(Debug, Clone, Copy)]
struct Known {
    points: u16,
    on: bool,
    /// The question that the latest STATE answered.
    answered: Option<u16>,
    /// Frames it confirmed.
    taken: u64,
}

/// An open session.
#[derive(Debug)]
struct Bar {
    socket: Arc<UdpSocket>,
    address: SocketAddr,
    token: u32,
    serial: String,
    rate: u8,
    sequence: u16,
    /// When each frame without an answer was sent, and how many answers were counted.
    waiting: Vec<Instant>,
    counted: u64,
    known: watch::Receiver<Known>,
    health: ConnectionHealth,
    listener: JoinHandle<()>,
    holds: Holds,
}

impl Drop for Bar {
    fn drop(&mut self) {
        // The task belongs to this session and must not outlive it. `release` ends the session itself.
        self.listener.abort();
    }
}

/// Takes in answers and keeps the session alive until the bar falls silent.
async fn listen(
    socket: Arc<UdpSocket>,
    bar: SocketAddr,
    token: u32,
    reports: watch::Sender<Known>,
    health: HealthSignal,
    (holds, serial): (Holds, String),
) {
    let mut heard = Instant::now();
    let mut asked = Instant::now();
    while heard.elapsed() < SILENCE {
        if let Ok((packet, _)) = timeout(KEEP / 5, receive(&socket)).await
            && packet.token == token
        {
            heard = Instant::now();
            reports.send_modify(|known| match packet.message {
                Message::State { points, on } => {
                    (known.points, known.on) = (points, on);
                    known.answered = Some(packet.sequence);
                }
                Message::Taken { .. } => known.taken += 1,
                _ => {}
            });
        }
        if asked.elapsed() >= KEEP {
            asked = Instant::now();
            // Sequence 0 is never used by a power command.
            let _unreliable = socket.send_to(&Packet::new(token, 0, Message::Keep).encode(), bar).await;
            if let Some(hold) = lock(&holds).get_mut(&serial) {
                hold.last_sent = Instant::now();
            }
        }
    }
    health.lost();
}

impl Bar {
    fn new(
        socket: Arc<UdpSocket>,
        address: SocketAddr,
        token: u32,
        serial: String,
        rate: u8,
        known: Known,
        holds: Holds,
    ) -> Self {
        let (reports, known) = watch::channel(known);
        let (signal, health) = ConnectionHealth::channel();
        let owner = (Arc::clone(&holds), serial.clone());
        let listener = tokio::spawn(listen(Arc::clone(&socket), address, token, reports, signal, owner));
        Self {
            socket,
            address,
            token,
            serial,
            rate,
            sequence: 0,
            waiting: Vec::new(),
            counted: 0,
            known,
            health,
            listener,
            holds,
        }
    }

    /// Sends at once or not at all. `false` means that the system has no room for the packet now.
    fn send(&mut self, message: Message) -> Result<bool, DeviceError> {
        self.sequence = self.sequence.checked_add(1).unwrap_or(1);
        let packet = Packet::new(self.token, self.sequence, message).encode();
        match self.socket.try_send_to(&packet, self.address) {
            Ok(_) => {
                if let Some(hold) = lock(&self.holds).get_mut(&self.serial) {
                    hold.last_sent = Instant::now();
                }
                Ok(true)
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(false),
            Err(error) => Err(DeviceError::Communication(error.to_string())),
        }
    }

    /// Frames the bar still holds, as far as we know.
    fn unfinished(&mut self) -> usize {
        let taken = self.known.borrow().taken;
        let answers = usize::try_from(taken - self.counted).unwrap_or(usize::MAX);
        self.counted = taken;
        self.waiting.drain(..answers.min(self.waiting.len()));
        self.waiting.retain(|sent| sent.elapsed() < FRAME_ANSWER);
        self.waiting.len()
    }
}

impl DeviceConnection for Bar {
    fn capabilities(&mut self) -> DeviceCapabilities {
        DeviceCapabilities {
            points: Some(self.known.borrow().points),
            power_control: PowerControl::Absolute,
            max_rate: Some(u32::from(self.rate.max(1))),
            // Half the time after which the bar would start its own program.
            refresh_interval: Some(Duration::from_millis(OWN_PROGRAM_MS / 2)),
        }
    }

    fn power(&self) -> Option<bool> {
        Some(self.known.borrow().on)
    }

    fn health(&self) -> ConnectionHealth {
        self.health.clone()
    }

    fn close(self: Box<Self>) -> BoxFuture<'static, Result<(), DeviceError>> {
        Box::pin(async move {
            self.listener.abort();
            end_session(&self.holds, &self.serial).await
        })
    }

    fn send_frame<'a>(&'a mut self, colors: &'a [Rgb8]) -> BoxFuture<'a, Result<FrameOutcome, DeviceError>> {
        Box::pin(async move {
            let points = usize::from(self.known.borrow().points);
            if colors.len() != points || points == 0 {
                return Ok(FrameOutcome::Rejected(format!("The bar has {points} points, not {}", colors.len())));
            }
            if self.unfinished() >= FRAME_BUFFERS {
                return Ok(FrameOutcome::Deferred);
            }
            let started = Instant::now();
            if !self.send(Message::Frame(wire_colors(colors)))? {
                return Ok(FrameOutcome::Deferred);
            }
            self.waiting.push(started);
            Ok(FrameOutcome::Sent { transfer: started.elapsed() })
        })
    }

    fn set_power(&mut self, on: bool) -> BoxFuture<'_, Result<Option<bool>, DeviceError>> {
        Box::pin(async move {
            for _ in 0..ATTEMPTS {
                // Repeating is harmless, because the command names a state (rule 6).
                if self.send(Message::Power(on))? {
                    let question = self.sequence;
                    let answer = self.known.wait_for(|known| known.answered == Some(question));
                    match timeout(ANSWER, answer).await {
                        Ok(Ok(known)) => return Ok(Some(known.on)),
                        Ok(Err(_)) => return Err(DeviceError::Lost),
                        Err(_) => {}
                    }
                } else {
                    sleep(Duration::from_millis(5)).await;
                }
            }
            // It may have been carried out all the same. An error says exactly that.
            Err(DeviceError::Communication("The bar did not confirm the power command".into()))
        })
    }
}

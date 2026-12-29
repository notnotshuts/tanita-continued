use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

const MAGIC: [u8; 4] = *b"TC02";
const PACKET_LEN: usize = 16;
const FLAG_LMB: u8 = 1;
const FLAG_RMB: u8 = 2;
const FLAG_PING: u8 = 4;
const GAME_W: f32 = 1024.0;
const GAME_H: f32 = 768.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoopPacket {
    pub flags: u8,
    pub seq: u8,
    pub x: f32,
    pub y: f32,
}

impl CoopPacket {
    pub fn encode(self) -> [u8; PACKET_LEN] {
        let mut buf = [0u8; PACKET_LEN];
        buf[0..4].copy_from_slice(&MAGIC);
        buf[4] = self.flags;
        buf[5] = self.seq;
        buf[8..12].copy_from_slice(&self.x.clamp(0.0, GAME_W).to_le_bytes());
        buf[12..16].copy_from_slice(&self.y.clamp(0.0, GAME_H).to_le_bytes());
        buf
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != PACKET_LEN || bytes[0..4] != MAGIC {
            return None;
        }
        let x = f32::from_le_bytes(bytes[8..12].try_into().ok()?);
        let y = f32::from_le_bytes(bytes[12..16].try_into().ok()?);
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        Some(Self {
            flags: bytes[4] & 0x07,
            seq: bytes[5],
            x: x.clamp(0.0, GAME_W),
            y: y.clamp(0.0, GAME_H),
        })
    }
}

pub struct CoopSession {
    socket: UdpSocket,
    peer: Option<SocketAddr>,
    pub peer_pos: (f32, f32),
    pub peer_buttons: i32,
    prev_peer_buttons: i32,
    last_rx: Option<Instant>,
    last_tx: Instant,
    last_local_buttons: i32,
    seq: u8,
    is_host: bool,
    pub rtt_ms: Option<u32>,
    ping_sent: Option<(u8, Instant)>,
}

impl CoopSession {
    pub fn host(port: u16) -> std::io::Result<Self> {
        let socket = UdpSocket::bind(("0.0.0.0", port))?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            peer: None,
            peer_pos: (GAME_W * 0.5, GAME_H * 0.5),
            peer_buttons: 0,
            prev_peer_buttons: 0,
            last_rx: None,
            last_tx: Instant::now() - Duration::from_secs(1),
            last_local_buttons: 0,
            seq: 0,
            is_host: true,
            rtt_ms: None,
            ping_sent: None,
        })
    }

    pub fn join(addr: &str) -> std::io::Result<Self> {
        let peer: SocketAddr = addr
            .parse()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        let socket = UdpSocket::bind("0.0.0.0:0")?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            peer: Some(peer),
            peer_pos: (GAME_W * 0.5, GAME_H * 0.5),
            peer_buttons: 0,
            prev_peer_buttons: 0,
            last_rx: None,
            last_tx: Instant::now() - Duration::from_secs(1),
            last_local_buttons: 0,
            seq: 0,
            is_host: false,
            rtt_ms: None,
            ping_sent: None,
        })
    }

    #[cfg(test)]
    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    pub fn connected(&self) -> bool {
        self.last_rx
            .is_some_and(|t| t.elapsed() < Duration::from_secs(3))
    }

    pub fn role_label(&self) -> &'static str {
        if self.is_host { "Host" } else { "Client" }
    }

    /// Returns `(peer_click_edge_buttons, peer_pos)` if the peer clicked this tick.
    pub fn tick(&mut self, local_pos: (f32, f32), local_buttons: i32) -> Option<(i32, (f32, f32))> {
        self.prev_peer_buttons = self.peer_buttons;
        let mut buf = [0u8; 64];
        while let Ok((n, src)) = self.socket.recv_from(&mut buf) {
            if let Some(pkt) = CoopPacket::decode(&buf[..n]) {
                if self.is_host {
                    self.peer = Some(src);
                } else if self.peer != Some(src) {
                    continue;
                }
                self.peer_pos = (pkt.x, pkt.y);
                let mut btns = 0;
                if pkt.flags & FLAG_LMB != 0 {
                    btns |= 1;
                }
                if pkt.flags & FLAG_RMB != 0 {
                    btns |= 2;
                }
                self.peer_buttons = btns;
                self.last_rx = Some(Instant::now());
                if pkt.flags & FLAG_PING != 0
                    && let Some((ps, sent_at)) = self.ping_sent
                    && pkt.seq == ps
                {
                    self.rtt_ms = Some(sent_at.elapsed().as_millis() as u32);
                    self.ping_sent = None;
                }
            }
        }

        let now = Instant::now();
        let edge_local = local_buttons != self.last_local_buttons;
        if let Some(peer) = self.peer
            && (edge_local || now.duration_since(self.last_tx) >= Duration::from_millis(33))
        {
            let mut flags = 0u8;
            if local_buttons & 1 != 0 {
                flags |= FLAG_LMB;
            }
            if local_buttons & 2 != 0 {
                flags |= FLAG_RMB;
            }
            self.seq = self.seq.wrapping_add(1);
            if self.ping_sent.is_none() || self.seq.is_multiple_of(30) {
                flags |= FLAG_PING;
                self.ping_sent = Some((self.seq, now));
            }
            let pkt = CoopPacket {
                flags,
                seq: self.seq,
                x: local_pos.0,
                y: local_pos.1,
            };
            let _ = self.socket.send_to(&pkt.encode(), peer);
            self.last_tx = now;
            self.last_local_buttons = local_buttons;
        }

        if !self.connected() {
            self.peer_buttons = 0;
            return None;
        }
        let rising = self.peer_buttons & !self.prev_peer_buttons;
        (rising != 0).then_some((rising, self.peer_pos))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_validation_and_loopback() {
        let p = CoopPacket {
            flags: FLAG_LMB | FLAG_PING,
            seq: 42,
            x: 320.5,
            y: 240.25,
        };
        assert_eq!(CoopPacket::decode(&p.encode()), Some(p));
        assert!(CoopPacket::decode(&[0u8; 8]).is_none());
        let mut bad = p.encode();
        bad[0] = b'X';
        assert!(CoopPacket::decode(&bad).is_none());
        let mut nan = p.encode();
        nan[8..12].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(CoopPacket::decode(&nan).is_none());

        let mut host = CoopSession::host(0).unwrap();
        let addr = host.local_addr().unwrap();
        let mut client = CoopSession::join(&format!("127.0.0.1:{}", addr.port())).unwrap();
        assert_eq!(client.tick((100.0, 200.0), 1), None);
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(host.tick((500.0, 400.0), 0), Some((1, (100.0, 200.0))));
        assert!(host.connected());
        std::thread::sleep(Duration::from_millis(5));
        let _ = client.tick((100.0, 200.0), 0);
        assert!(client.connected());
    }
}

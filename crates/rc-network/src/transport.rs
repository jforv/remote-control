use crate::{
    recv_encrypted_frame, send_encrypted_frame, NetworkError, SessionStateMachine, TrustedDevice,
    TrustedDeviceStore,
};
use getrandom::SysRng;
use rand_core::{Rng, UnwrapErr};
use rc_crypto::{ChaCha20Poly1305Cipher, CryptoError, PacketCipher, PairingSession, Role};
use rc_protocol::{
    decode_control_envelope, encode_control_envelope, ControlCommand, ControlEnvelope, HostEvent,
    PointerDatagram, PROTOCOL_MAGIC, PROTOCOL_VERSION,
};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use x25519_dalek::{EphemeralSecret, PublicKey};

const CHANNEL_POINTER: u8 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PairHello {
    client_pub: [u8; 32],
    device_id: String,
    device_name: String,
    pin_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PairAck {
    host_pub: [u8; 32],
    udp_port: u16,
    session_salt: [u8; 16],
}

fn pointer_aad(seq: u64) -> [u8; 12] {
    let mut aad = [0u8; 12];
    aad[0..2].copy_from_slice(&PROTOCOL_MAGIC);
    aad[2] = PROTOCOL_VERSION;
    aad[3] = CHANNEL_POINTER;
    aad[4..12].copy_from_slice(&seq.to_be_bytes());
    aad
}

async fn write_plain_msg<T: Serialize>(
    stream: &mut TcpStream,
    msg: &T,
) -> Result<(), NetworkError> {
    let bytes = postcard::to_allocvec(msg)
        .map_err(|e| NetworkError::Protocol(rc_protocol::ProtocolError::Codec(e.to_string())))?;
    let len = u32::try_from(bytes.len()).map_err(|_| {
        NetworkError::Protocol(rc_protocol::ProtocolError::FrameTooLarge {
            size: bytes.len(),
            max: rc_protocol::MAX_CONTROL_FRAME_BYTES,
        })
    })?;
    stream.write_all(&len.to_be_bytes()).await?;
    stream.write_all(&bytes).await?;
    stream.flush().await?;
    Ok(())
}

async fn read_plain_msg<T: for<'de> Deserialize<'de>>(
    stream: &mut TcpStream,
) -> Result<T, NetworkError> {
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > rc_protocol::MAX_CONTROL_FRAME_BYTES {
        return Err(NetworkError::Protocol(
            rc_protocol::ProtocolError::FrameTooLarge {
                size: len,
                max: rc_protocol::MAX_CONTROL_FRAME_BYTES,
            },
        ));
    }
    let mut buf = vec![0u8; len];
    stream.read_exact(&mut buf).await?;
    postcard::from_bytes(&buf)
        .map_err(|e| NetworkError::Protocol(rc_protocol::ProtocolError::Codec(e.to_string())))
}

/// Dual-channel (`TCP` control + `UDP` 120 Hz pointer) host listener.
pub struct LanHostServer {
    tcp: TcpListener,
    udp: Arc<UdpSocket>,
    tcp_addr: SocketAddr,
    udp_port: u16,
}

impl LanHostServer {
    pub async fn bind(bind_addr: &str) -> Result<Self, NetworkError> {
        let tcp = TcpListener::bind(bind_addr).await?;
        let tcp_addr = tcp.local_addr()?;
        let udp_bind = format!("{}:0", tcp_addr.ip());
        let udp = UdpSocket::bind(&udp_bind).await?;
        let udp_port = udp.local_addr()?.port();
        Ok(Self {
            tcp,
            udp: Arc::new(udp),
            tcp_addr,
            udp_port,
        })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.tcp_addr
    }

    pub fn udp_port(&self) -> u16 {
        self.udp_port
    }

    /// Accepts one client connection, verifies `PIN` / `TTL` / revocation, completes `X25519`,
    /// records the trusted device, and returns an authenticated `LanHostSession`.
    pub async fn accept_and_pair(
        &self,
        pairing: PairingSession,
        trust_store: &dyn TrustedDeviceStore,
        now_unix: u64,
    ) -> Result<LanHostSession, NetworkError> {
        let (mut stream, _) = self.tcp.accept().await?;
        let hello: PairHello = read_plain_msg(&mut stream).await?;

        if trust_store.is_revoked(&hello.device_id) {
            return Err(NetworkError::SessionRevoked);
        }
        if !pairing.verify_pin(&hello.pin_code) {
            return Err(NetworkError::Crypto(CryptoError::InvalidPairingToken));
        }

        let host_pub = pairing.public_key().to_bytes();
        let pub_fp = pairing.bundle().pubkey_fingerprint.clone();
        let shared = pairing.complete(hello.client_pub, now_unix)?;

        let mut session_salt = [0u8; 16];
        let mut rng = UnwrapErr(SysRng);
        rng.fill_bytes(&mut session_salt);

        write_plain_msg(
            &mut stream,
            &PairAck {
                host_pub,
                udp_port: self.udp_port,
                session_salt,
            },
        )
        .await?;

        trust_store.trust_device(TrustedDevice {
            device_id: hello.device_id.clone(),
            device_name: hello.device_name,
            pubkey_fingerprint: pub_fp,
            paired_at_unix: now_unix,
            revoked: false,
        })?;

        let fsm_cipher =
            ChaCha20Poly1305Cipher::from_shared_secret(&shared, &session_salt, Role::Host)?;
        let stream_cipher =
            ChaCha20Poly1305Cipher::from_shared_secret(&shared, &session_salt, Role::Host)?;

        let mut fsm = SessionStateMachine::new(0);
        fsm.begin_pairing()?;
        fsm.establish(hello.device_id, Box::new(fsm_cipher))?;

        Ok(LanHostSession {
            stream,
            udp: Arc::clone(&self.udp),
            stream_cipher,
            fsm,
            tx_seq: 1,
        })
    }
}

/// Split control channel for receiving encrypted commands and sending host events over `TCP`.
pub struct LanHostControlChannel {
    stream: TcpStream,
    stream_cipher: ChaCha20Poly1305Cipher,
    fsm: Arc<std::sync::Mutex<SessionStateMachine>>,
    tx_seq: u64,
}

impl LanHostControlChannel {
    pub async fn recv_command(&mut self, now_micros: u64) -> Result<ControlCommand, NetworkError> {
        let (seq, pt) = recv_encrypted_frame(&mut self.stream, &self.stream_cipher).await?;
        let env = {
            let mut fsm = self
                .fsm
                .lock()
                .map_err(|_| NetworkError::Io(std::io::Error::other("session lock poisoned")))?;
            fsm.accept_control_bytes(seq, &pt, now_micros)?
        };
        match env {
            ControlEnvelope::Command { command, .. } => Ok(command),
            ControlEnvelope::Event { .. } => Err(NetworkError::Protocol(
                rc_protocol::ProtocolError::Codec("expected command envelope".to_string()),
            )),
        }
    }

    pub async fn send_event(&mut self, event: HostEvent) -> Result<(), NetworkError> {
        let seq = self.tx_seq;
        self.tx_seq += 1;
        let env = ControlEnvelope::Event { seq, event };
        let encoded = encode_control_envelope(&env)?;
        send_encrypted_frame(&mut self.stream, &self.stream_cipher, seq, &encoded).await
    }
}

/// Split high-rate pointer datagram channel for receiving encrypted 120 Hz `UDP` datagrams.
pub struct LanHostPointerChannel {
    udp: Arc<UdpSocket>,
    fsm: Arc<std::sync::Mutex<SessionStateMachine>>,
}

impl LanHostPointerChannel {
    pub async fn recv_pointer_datagram(
        &mut self,
        now_micros: u64,
    ) -> Result<PointerDatagram, NetworkError> {
        let mut buf = [0u8; 256];
        let (len, _) = self.udp.recv_from(&mut buf).await?;
        if len < 8 {
            return Err(NetworkError::Protocol(
                rc_protocol::ProtocolError::Truncated {
                    expected: 8,
                    actual: len,
                },
            ));
        }
        let seq = u64::from_be_bytes(buf[0..8].try_into().unwrap_or([0; 8]));
        let mut fsm = self
            .fsm
            .lock()
            .map_err(|_| NetworkError::Io(std::io::Error::other("session lock poisoned")))?;
        fsm.accept_pointer_datagram(&buf[8..len], seq, now_micros)
    }
}

/// Authenticated encrypted host session over `TCP` + `UDP`.
pub struct LanHostSession {
    stream: TcpStream,
    udp: Arc<UdpSocket>,
    stream_cipher: ChaCha20Poly1305Cipher,
    fsm: SessionStateMachine,
    tx_seq: u64,
}

impl LanHostSession {
    /// Splits the host session into independent `TCP` control and `UDP` pointer channels.
    pub fn into_split(self) -> (LanHostControlChannel, LanHostPointerChannel) {
        let fsm = Arc::new(std::sync::Mutex::new(self.fsm));
        (
            LanHostControlChannel {
                stream: self.stream,
                stream_cipher: self.stream_cipher,
                fsm: Arc::clone(&fsm),
                tx_seq: self.tx_seq,
            },
            LanHostPointerChannel { udp: self.udp, fsm },
        )
    }

    pub async fn recv_command(&mut self, now_micros: u64) -> Result<ControlCommand, NetworkError> {
        let (seq, pt) = recv_encrypted_frame(&mut self.stream, &self.stream_cipher).await?;
        let env = self.fsm.accept_control_bytes(seq, &pt, now_micros)?;
        match env {
            ControlEnvelope::Command { command, .. } => Ok(command),
            ControlEnvelope::Event { .. } => Err(NetworkError::Protocol(
                rc_protocol::ProtocolError::Codec("expected command envelope".to_string()),
            )),
        }
    }

    pub async fn send_event(&mut self, event: HostEvent) -> Result<(), NetworkError> {
        let seq = self.tx_seq;
        self.tx_seq += 1;
        let env = ControlEnvelope::Event { seq, event };
        let encoded = encode_control_envelope(&env)?;
        send_encrypted_frame(&mut self.stream, &self.stream_cipher, seq, &encoded).await
    }

    pub async fn recv_pointer_datagram(
        &mut self,
        now_micros: u64,
    ) -> Result<PointerDatagram, NetworkError> {
        let mut buf = [0u8; 256];
        let (len, _) = self.udp.recv_from(&mut buf).await?;
        if len < 8 {
            return Err(NetworkError::Protocol(
                rc_protocol::ProtocolError::Truncated {
                    expected: 8,
                    actual: len,
                },
            ));
        }
        let seq = u64::from_be_bytes(buf[0..8].try_into().unwrap_or([0; 8]));
        self.fsm
            .accept_pointer_datagram(&buf[8..len], seq, now_micros)
    }
}

/// Split mobile control sender over `TCP`.
pub struct LanMobileControlTx {
    writer: OwnedWriteHalf,
    cipher: Arc<ChaCha20Poly1305Cipher>,
    tx_ctrl_seq: u64,
}

impl LanMobileControlTx {
    pub async fn send_command(&mut self, command: ControlCommand) -> Result<(), NetworkError> {
        let seq = self.tx_ctrl_seq;
        self.tx_ctrl_seq += 1;
        let env = ControlEnvelope::Command { seq, command };
        let encoded = encode_control_envelope(&env)?;
        send_encrypted_frame(&mut self.writer, self.cipher.as_ref(), seq, &encoded).await
    }
}

/// Split mobile event receiver over `TCP`.
pub struct LanMobileControlRx {
    reader: OwnedReadHalf,
    cipher: Arc<ChaCha20Poly1305Cipher>,
}

impl LanMobileControlRx {
    pub async fn recv_event(&mut self) -> Result<HostEvent, NetworkError> {
        let (_seq, pt) = recv_encrypted_frame(&mut self.reader, self.cipher.as_ref()).await?;
        match decode_control_envelope(&pt)? {
            ControlEnvelope::Event { event, .. } => Ok(event),
            ControlEnvelope::Command { .. } => Err(NetworkError::Protocol(
                rc_protocol::ProtocolError::Codec("expected event envelope".to_string()),
            )),
        }
    }
}

/// Split mobile 120 Hz pointer datagram sender over `UDP`.
pub struct LanMobilePointerTx {
    udp: UdpSocket,
    cipher: Arc<ChaCha20Poly1305Cipher>,
    tx_ptr_seq: u64,
}

impl LanMobilePointerTx {
    pub async fn send_pointer_datagram(
        &mut self,
        mut dg: PointerDatagram,
    ) -> Result<(), NetworkError> {
        let seq = self.tx_ptr_seq;
        self.tx_ptr_seq += 1;
        dg.seq = seq;
        let aad = pointer_aad(seq);
        let ct = self.cipher.seal(seq, &aad, &dg.encode_fixed())?;
        let mut pkt = Vec::with_capacity(8 + ct.len());
        pkt.extend_from_slice(&seq.to_be_bytes());
        pkt.extend_from_slice(&ct);
        self.udp.send(&pkt).await?;
        Ok(())
    }
}

/// Authenticated encrypted mobile client over `TCP` + `UDP`.
pub struct LanMobileSession {
    stream: TcpStream,
    udp: UdpSocket,
    cipher: ChaCha20Poly1305Cipher,
    tx_ctrl_seq: u64,
    tx_ptr_seq: u64,
}

impl LanMobileSession {
    /// Splits the mobile session into full-duplex `TCP` control TX/RX and `UDP` pointer TX channels.
    pub fn into_split(self) -> (LanMobileControlTx, LanMobileControlRx, LanMobilePointerTx) {
        let (reader, writer) = self.stream.into_split();
        let cipher = Arc::new(self.cipher);
        (
            LanMobileControlTx {
                writer,
                cipher: Arc::clone(&cipher),
                tx_ctrl_seq: self.tx_ctrl_seq,
            },
            LanMobileControlRx {
                reader,
                cipher: Arc::clone(&cipher),
            },
            LanMobilePointerTx {
                udp: self.udp,
                cipher,
                tx_ptr_seq: self.tx_ptr_seq,
            },
        )
    }

    pub async fn connect_and_pair(
        host_addr: SocketAddr,
        pin_code: impl Into<String>,
        device_id: impl Into<String>,
        device_name: impl Into<String>,
    ) -> Result<Self, NetworkError> {
        let mut stream = TcpStream::connect(host_addr).await?;
        let mut rng = UnwrapErr(SysRng);
        let secret = EphemeralSecret::random_from_rng(&mut rng);
        let client_pub = PublicKey::from(&secret).to_bytes();

        write_plain_msg(
            &mut stream,
            &PairHello {
                client_pub,
                device_id: device_id.into(),
                device_name: device_name.into(),
                pin_code: pin_code.into(),
            },
        )
        .await?;

        let ack: PairAck = read_plain_msg(&mut stream).await?;
        let host_pub = PublicKey::from(ack.host_pub);
        let shared = secret.diffie_hellman(&host_pub).to_bytes();
        let cipher =
            ChaCha20Poly1305Cipher::from_shared_secret(&shared, &ack.session_salt, Role::Mobile)?;

        let udp_bind = format!("{}:0", stream.local_addr()?.ip());
        let udp = UdpSocket::bind(&udp_bind).await?;
        udp.connect(SocketAddr::new(host_addr.ip(), ack.udp_port))
            .await?;

        Ok(Self {
            stream,
            udp,
            cipher,
            tx_ctrl_seq: 1,
            tx_ptr_seq: 1,
        })
    }

    pub async fn send_command(&mut self, command: ControlCommand) -> Result<(), NetworkError> {
        let seq = self.tx_ctrl_seq;
        self.tx_ctrl_seq += 1;
        let env = ControlEnvelope::Command { seq, command };
        let encoded = encode_control_envelope(&env)?;
        send_encrypted_frame(&mut self.stream, &self.cipher, seq, &encoded).await
    }

    pub async fn recv_event(&mut self) -> Result<HostEvent, NetworkError> {
        let (_seq, pt) = recv_encrypted_frame(&mut self.stream, &self.cipher).await?;
        match decode_control_envelope(&pt)? {
            ControlEnvelope::Event { event, .. } => Ok(event),
            ControlEnvelope::Command { .. } => Err(NetworkError::Protocol(
                rc_protocol::ProtocolError::Codec("expected event envelope".to_string()),
            )),
        }
    }

    pub async fn send_pointer_datagram(
        &mut self,
        mut dg: PointerDatagram,
    ) -> Result<(), NetworkError> {
        let seq = self.tx_ptr_seq;
        self.tx_ptr_seq += 1;
        dg.seq = seq;
        let aad = pointer_aad(seq);
        let ct = self.cipher.seal(seq, &aad, &dg.encode_fixed())?;
        let mut pkt = Vec::with_capacity(8 + ct.len());
        pkt.extend_from_slice(&seq.to_be_bytes());
        pkt.extend_from_slice(&ct);
        self.udp.send(&pkt).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InMemoryTrustStore;
    use rc_protocol::PointerMode;

    #[tokio::test]
    async fn full_tcp_udp_pairing_and_encrypted_transport() {
        let server = LanHostServer::bind("127.0.0.1:0").await.expect("bind");
        let addr = server.local_addr();
        let trust_store = InMemoryTrustStore::new();

        let pairing = PairingSession::create("Test-PC", "127.0.0.1", addr.port(), 1_000, 120);
        let pin = pairing.bundle().pin_code.clone();

        let client_task = tokio::spawn(async move {
            LanMobileSession::connect_and_pair(addr, pin, "mobile-1", "iPhone 16")
                .await
                .expect("client pair")
        });

        let mut host_session = server
            .accept_and_pair(pairing, &trust_store, 1_010)
            .await
            .expect("host accept");
        let mut mobile_session = client_task.await.expect("client join");

        assert!(!trust_store.is_revoked("mobile-1"));
        assert_eq!(trust_store.list_devices().len(), 1);

        // Send encrypted ControlCommand over TCP
        mobile_session
            .send_command(ControlCommand::NextSlide)
            .await
            .expect("send cmd");
        let cmd = host_session.recv_command(1_000).await.expect("recv cmd");
        assert_eq!(cmd, ControlCommand::NextSlide);

        // Send encrypted Pong event back over TCP
        host_session
            .send_event(HostEvent::Pong(99))
            .await
            .expect("send event");
        let ev = mobile_session.recv_event().await.expect("recv event");
        assert_eq!(ev, HostEvent::Pong(99));

        // Send encrypted PointerDatagram over UDP
        mobile_session
            .send_pointer_datagram(PointerDatagram {
                seq: 0,
                timestamp_us: 8_333,
                x_norm: 0.65,
                y_norm: 0.35,
                mode: PointerMode::Laser,
                pressure: 255,
            })
            .await
            .expect("send dg");
        let dg = host_session
            .recv_pointer_datagram(2_000)
            .await
            .expect("recv dg");
        assert_eq!(dg.mode, PointerMode::Laser);
        assert!((dg.x_norm - 0.65).abs() < 1e-6);

        // Revoked device is rejected on next pairing attempt
        trust_store.revoke_device("mobile-1").expect("revoke");
        let pairing2 = PairingSession::create("Test-PC", "127.0.0.1", addr.port(), 1_020, 120);
        let pin2 = pairing2.bundle().pin_code.clone();
        let _c2 = tokio::spawn(async move {
            let _ = LanMobileSession::connect_and_pair(addr, pin2, "mobile-1", "iPhone 16").await;
        });
        let err = server
            .accept_and_pair(pairing2, &trust_store, 1_025)
            .await
            .err()
            .expect("must reject revoked device");
        assert!(matches!(err, NetworkError::SessionRevoked));
    }

    #[tokio::test]
    async fn stream_120hz_pointer_datagrams_under_20ms_p95() {
        let server = LanHostServer::bind("127.0.0.1:0").await.expect("bind");
        let addr = server.local_addr();
        let trust_store = InMemoryTrustStore::new();
        let pairing = PairingSession::create("Host-PC", "127.0.0.1", addr.port(), 1_000, 120);
        let pin = pairing.bundle().pin_code.clone();

        let client_task = tokio::spawn(async move {
            LanMobileSession::connect_and_pair(addr, pin, "mobile-120hz", "Stage Phone")
                .await
                .expect("client pair")
        });

        let host_session = server
            .accept_and_pair(pairing, &trust_store, 1_010)
            .await
            .expect("host accept");
        let mut mobile = client_task.await.expect("client join");
        let (_ctrl, mut ptr) = host_session.into_split();

        let total = 120usize;
        let mut latencies_us = Vec::with_capacity(total);

        for i in 0..total {
            let mode = match i {
                0..=39 => PointerMode::Laser,
                40..=79 => PointerMode::Spotlight,
                80 => PointerMode::InkDown,
                81..=118 => PointerMode::InkMove,
                _ => PointerMode::InkUp,
            };
            let t0 = std::time::Instant::now();
            mobile
                .send_pointer_datagram(PointerDatagram {
                    seq: 0,
                    timestamp_us: (i as u32) * 8_333,
                    x_norm: (i as f32) / total as f32,
                    y_norm: 0.5,
                    mode,
                    pressure: 255,
                })
                .await
                .expect("send datagram");

            let dg = ptr
                .recv_pointer_datagram((i as u64 + 1) * 8_333)
                .await
                .expect("recv datagram");
            latencies_us.push(t0.elapsed().as_micros());
            assert_eq!(dg.mode, mode);
        }

        latencies_us.sort_unstable();
        let p95_idx = ((total as f64) * 0.95).ceil() as usize - 1;
        let p95_us = latencies_us[p95_idx];
        assert!(
            p95_us < 20_000,
            "expected < 20 ms p95 localhost datagram latency, got {p95_us} us"
        );
    }

    #[tokio::test]
    async fn encrypted_slide_state_notes_and_preview_sync_under_50ms() {
        use rc_protocol::{OverlayMode, SlideState};

        let server = LanHostServer::bind("127.0.0.1:0").await.expect("bind");
        let addr = server.local_addr();
        let trust_store = InMemoryTrustStore::new();
        let pairing = PairingSession::create("Host-PC", "127.0.0.1", addr.port(), 1_000, 120);
        let pin = pairing.bundle().pin_code.clone();

        let client_task = tokio::spawn(async move {
            LanMobileSession::connect_and_pair(addr, pin, "mobile-sync", "Stage Tablet")
                .await
                .expect("client pair")
        });

        let host_session = server
            .accept_and_pair(pairing, &trust_store, 1_010)
            .await
            .expect("host accept");
        let mobile_session = client_task.await.expect("client join");

        let (mut host_ctrl, _host_ptr) = host_session.into_split();
        let (mut mob_tx, mut mob_rx, _mob_ptr) = mobile_session.into_split();

        mob_tx
            .send_command(ControlCommand::NextSlide)
            .await
            .expect("send cmd");
        let cmd = host_ctrl.recv_command(1_000).await.expect("recv cmd");
        assert_eq!(cmd, ControlCommand::NextSlide);

        let sync_events = vec![
            HostEvent::SlideStateChanged(SlideState {
                app_name: "Apple Keynote".to_string(),
                current_slide: 2,
                total_slides: 15,
                is_presenting: true,
                blank_mode: None,
                overlay_mode: OverlayMode::Hidden,
            }),
            HostEvent::SpeakerNotesUpdated {
                slide_index: 2,
                notes: "Highlight 20 ms p95 latency".to_string(),
            },
            HostEvent::SlidePreviewUpdated {
                slide_index: 2,
                blake3_hash: [7u8; 32],
                png_bytes: vec![0x89, 0x50, 0x4E, 0x47, 1, 2, 3, 4],
            },
        ];

        let t0 = std::time::Instant::now();
        for ev in &sync_events {
            host_ctrl.send_event(ev.clone()).await.expect("send event");
        }

        let mut received = Vec::with_capacity(sync_events.len());
        for _ in 0..sync_events.len() {
            received.push(mob_rx.recv_event().await.expect("recv event"));
        }
        let elapsed_ms = t0.elapsed().as_millis();
        assert!(
            elapsed_ms < 50,
            "expected < 50 ms sync, got {elapsed_ms} ms"
        );
        assert_eq!(received, sync_events);
    }
}

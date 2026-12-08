use crate::NetworkError;
use rc_algorithms::TokenBucket;
use rc_crypto::{PacketCipher, ReplayWindow};
use rc_protocol::{decode_control_envelope, ControlEnvelope, PointerDatagram};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Pairing,
    Connected,
    Reconnecting,
    Revoked,
}

impl SessionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Pairing => "Pairing",
            Self::Connected => "Connected",
            Self::Reconnecting => "Reconnecting",
            Self::Revoked => "Revoked",
        }
    }
}

/// Authenticated session lifecycle state machine with replay & dual rate-limit guards.
pub struct SessionStateMachine {
    state: SessionState,
    device_id: Option<String>,
    cipher: Option<Box<dyn PacketCipher>>,
    control_replay: ReplayWindow,
    pointer_replay: ReplayWindow,
    control_bucket: TokenBucket,
    pointer_bucket: TokenBucket,
}

impl SessionStateMachine {
    pub fn new(now_micros: u64) -> Self {
        Self {
            state: SessionState::Idle,
            device_id: None,
            cipher: None,
            control_replay: ReplayWindow::new(),
            pointer_replay: ReplayWindow::new(),
            control_bucket: TokenBucket::new(10.0, 20.0, now_micros),
            pointer_bucket: TokenBucket::new(30.0, 140.0, now_micros),
        }
    }

    pub fn state(&self) -> SessionState {
        self.state
    }

    pub fn device_id(&self) -> Option<&str> {
        self.device_id.as_deref()
    }

    pub fn begin_pairing(&mut self) -> Result<(), NetworkError> {
        match self.state {
            SessionState::Idle | SessionState::Pairing => {
                self.state = SessionState::Pairing;
                Ok(())
            }
            other => Err(NetworkError::InvalidTransition {
                from: other.as_str(),
                action: "begin_pairing",
            }),
        }
    }

    pub fn establish(
        &mut self,
        device_id: impl Into<String>,
        cipher: Box<dyn PacketCipher>,
    ) -> Result<(), NetworkError> {
        match self.state {
            SessionState::Pairing | SessionState::Reconnecting => {
                self.device_id = Some(device_id.into());
                self.cipher = Some(cipher);
                self.control_replay = ReplayWindow::new();
                self.pointer_replay = ReplayWindow::new();
                self.state = SessionState::Connected;
                Ok(())
            }
            other => Err(NetworkError::InvalidTransition {
                from: other.as_str(),
                action: "establish",
            }),
        }
    }

    pub fn mark_reconnecting(&mut self) -> Result<(), NetworkError> {
        if self.state == SessionState::Connected {
            self.state = SessionState::Reconnecting;
            Ok(())
        } else {
            Err(NetworkError::InvalidTransition {
                from: self.state.as_str(),
                action: "mark_reconnecting",
            })
        }
    }

    pub fn revoke(&mut self) {
        self.state = SessionState::Revoked;
        self.cipher = None;
    }

    pub fn accept_control_bytes(
        &mut self,
        seq: u64,
        encoded_envelope: &[u8],
        now_micros: u64,
    ) -> Result<ControlEnvelope, NetworkError> {
        if self.state != SessionState::Connected {
            return Err(NetworkError::SessionRevoked);
        }
        if !self.control_bucket.try_acquire(1.0, now_micros) {
            return Err(NetworkError::RateLimited("control"));
        }
        self.control_replay.check_and_accept(seq)?;
        let env = decode_control_envelope(encoded_envelope)?;
        Ok(env)
    }

    pub fn accept_pointer_datagram(
        &mut self,
        encrypted: &[u8],
        seq: u64,
        now_micros: u64,
    ) -> Result<PointerDatagram, NetworkError> {
        if self.state != SessionState::Connected {
            return Err(NetworkError::SessionRevoked);
        }
        if !self.pointer_bucket.try_acquire(1.0, now_micros) {
            return Err(NetworkError::RateLimited("pointer"));
        }
        self.pointer_replay.check_and_accept(seq)?;
        let cipher = self.cipher.as_ref().ok_or(NetworkError::SessionRevoked)?;
        let mut aad = [0u8; 12];
        aad[0..2].copy_from_slice(&rc_protocol::PROTOCOL_MAGIC);
        aad[2] = rc_protocol::PROTOCOL_VERSION;
        aad[3] = 2;
        aad[4..12].copy_from_slice(&seq.to_be_bytes());
        let pt = cipher.open(seq, &aad, encrypted)?;
        Ok(PointerDatagram::decode_fixed(&pt)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::{recv_encrypted_frame, send_encrypted_frame};
    use rc_crypto::{ChaCha20Poly1305Cipher, PairingSession, Role};
    use rc_protocol::{encode_control_envelope, ControlCommand, PointerMode};
    use x25519_dalek::{EphemeralSecret, PublicKey};

    #[tokio::test]
    async fn end_to_end_encrypted_pairing_and_duplex_loopback() {
        let pairing = PairingSession::create("MacBook", "127.0.0.1", 47890, 100, 120);
        let host_pub = pairing.public_key();
        let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
        let mobile_secret = EphemeralSecret::random_from_rng(&mut rng);
        let mobile_pub = PublicKey::from(&mobile_secret);

        let host_shared = pairing
            .complete(mobile_pub.to_bytes(), 110)
            .expect("within TTL");
        let mobile_shared = mobile_secret.diffie_hellman(&host_pub).to_bytes();

        let host_cipher =
            ChaCha20Poly1305Cipher::from_shared_secret(&host_shared, b"sid-1", Role::Host)
                .expect("host cipher");
        let mobile_cipher =
            ChaCha20Poly1305Cipher::from_shared_secret(&mobile_shared, b"sid-1", Role::Mobile)
                .expect("mobile cipher");

        let mut fsm = SessionStateMachine::new(0);
        assert!(fsm.establish("iphone", Box::new(host_cipher)).is_err());
        fsm.begin_pairing().expect("begin pairing");

        let host_cipher_2 =
            ChaCha20Poly1305Cipher::from_shared_secret(&host_shared, b"sid-1", Role::Host)
                .expect("host cipher 2");
        let host_cipher_3 =
            ChaCha20Poly1305Cipher::from_shared_secret(&host_shared, b"sid-1", Role::Host)
                .expect("host cipher 3");
        fsm.establish("iphone-15", Box::new(host_cipher_2))
            .expect("establish");

        // Duplex stream test
        let (mut client_stream, mut server_stream) = tokio::io::duplex(4096);
        let env = ControlEnvelope::Command {
            seq: 1,
            command: ControlCommand::NextSlide,
        };
        let encoded = encode_control_envelope(&env).expect("encode");
        send_encrypted_frame(&mut client_stream, &mobile_cipher, 1, &encoded)
            .await
            .expect("send frame");

        let (seq, pt) = recv_encrypted_frame(&mut server_stream, &host_cipher_3)
            .await
            .expect("recv frame");
        let accepted = fsm
            .accept_control_bytes(seq, &pt, 1_000)
            .expect("accept command");
        assert_eq!(accepted, env);

        // Replay of seq=1 must fail
        assert!(fsm.accept_control_bytes(1, &pt, 2_000).is_err());

        // Pointer datagram test
        let dg = PointerDatagram {
            seq: 1,
            timestamp_us: 8_333,
            x_norm: 0.5,
            y_norm: 0.5,
            mode: PointerMode::Laser,
            pressure: 255,
        };
        let mut aad = [0u8; 12];
        aad[0..2].copy_from_slice(&rc_protocol::PROTOCOL_MAGIC);
        aad[2] = rc_protocol::PROTOCOL_VERSION;
        aad[3] = 2;
        aad[4..12].copy_from_slice(&1u64.to_be_bytes());
        let enc_dg = mobile_cipher
            .seal(1, &aad, &dg.encode_fixed())
            .expect("seal dg");
        let dec_dg = fsm
            .accept_pointer_datagram(&enc_dg, 1, 3_000)
            .expect("accept dg");
        assert_eq!(dec_dg, dg);
    }
}

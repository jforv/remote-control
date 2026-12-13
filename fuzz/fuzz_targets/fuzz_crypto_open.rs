#![no_main]

use libfuzzer_sys::fuzz_target;
use rc_crypto::{parse_pairing_uri, ChaCha20Poly1305Cipher, PacketCipher, ReplayWindow, Role};

fuzz_target!(|data: &[u8]| {
    if let Ok(cipher) = ChaCha20Poly1305Cipher::from_shared_secret(&[42u8; 32], b"fuzz-salt", Role::Host) {
        if data.len() >= 8 {
            let seq = u64::from_be_bytes([
                data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7],
            ]);
            let _ = cipher.open(seq, b"SD\x01\x01", &data[8..]);
            let mut window = ReplayWindow::new();
            let _ = window.check_and_accept(seq);
        } else {
            let _ = cipher.open(1, b"SD\x01\x01", data);
        }
    }
    if let Ok(s) = std::str::from_utf8(data) {
        let _ = parse_pairing_uri(s);
    }
});

#![no_main]

use libfuzzer_sys::fuzz_target;
use rc_protocol::{decode_control_envelope, encode_control_envelope, PointerDatagram};

fuzz_target!(|data: &[u8]| {
    if let Ok(env) = decode_control_envelope(data) {
        let _ = encode_control_envelope(&env);
    }
    if let Ok(dg) = PointerDatagram::decode_fixed(data) {
        let _ = dg.encode_fixed();
    }
});

# Release Signing, Notarization & Fuzzing Runbook

## 1. GitHub Actions Release Pipeline
Tagging `vX.Y.Z` (or dispatching `.github/workflows/release.yml`) runs full TS + Rust verification before building Desktop and Mobile store artifacts.

### Required Repository Secrets
- **macOS Code Signing & Apple Notarization:**
  - `APPLE_CERTIFICATE` (base64 `.p12` Developer ID Application certificate)
  - `APPLE_CERTIFICATE_PASSWORD`
  - `APPLE_SIGNING_IDENTITY`
  - `APPLE_ID`
  - `APPLE_PASSWORD` (app-specific password)
  - `APPLE_TEAM_ID`
- **Windows Authenticode Signing:**
  - `WINDOWS_CERTIFICATE` (base64 `.pfx` EV/OV code-signing certificate)
  - `WINDOWS_CERTIFICATE_PASSWORD`
- **iOS TestFlight:**
  - `APP_STORE_CONNECT_API_KEY` (and matching Apple distribution cert/provisioning profile)
- **Google Play Internal Track:**
  - `GOOGLE_PLAY_SERVICE_ACCOUNT_JSON` (Play Console API JSON with Release Manager permission)

## 2. Adversarial Fuzzing (`cargo-fuzz`)
Run nightly libFuzzer targets locally against the wire decoder and ChaCha20-Poly1305 AEAD receiver:

```bash
cargo +nightly fuzz run fuzz_protocol_decode -- -max_total_time=60
cargo +nightly fuzz run fuzz_crypto_open -- -max_total_time=60
```

Stable CI also executes deterministic 10,000-input fuzz-smoke tests in `rc-protocol::codec` and `rc-crypto::cipher`.

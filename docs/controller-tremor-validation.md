# Validation record

Validation performed on Windows on 2026-10-12, against ALVR tag v20.14.1.

## Native validation follow-up

MSVC 14.44.35207 and Windows SDK 10.0.26100.0 were successfully installed after system-drive
space became available. LLVM was subsequently installed to resolve the OpenVR bindgen failure
(`libclang.dll` missing). Set `$env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin'` before building.
The following checks were then executed successfully:

- `cargo test -p alvr_session --locked --offline`: 5 tests passed, including legacy session migration.
- `cargo test -p alvr_server_core tracking:: --locked --offline -- --nocapture`: 7 tests passed,
  including TrackingManager integration, disabled behavior, and independent controllers.
- `cargo check -p alvr_dashboard -p alvr_server_openvr --locked --offline`: passed.

Native synthetic measurements match the portable results below. Full release packaging and
headset testing remain unperformed. The initial blocked results below are historical and are
superseded by this follow-up for the native tests and dashboard/OpenVR compilation check.

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| Portable harness formatting | Passed |
| Actual filter source compiled for `wasm32-wasip1`, run with Wasmtime 30.0.2 | 5 tests passed, 0 failed |
| Native `cargo test -p alvr_server_core tracking::tremor --locked -- --nocapture` | Blocked: `link.exe` missing before project code compilation |
| Native `cargo check -p alvr_session -p alvr_server_core --locked --offline` | Blocked: `link.exe` missing |
| TrackingManager integration and legacy session migration tests | Added, not executed |
| Dashboard/OpenVR compilation and full streamer build | Not completed; MSVC/SDK prerequisites unavailable |
| SteamVR submission, dashboard live switching, stock Quest connectivity, physical tracking loss | Source reviewed, not hardware tested |

The portable harness includes **the actual** `alvr/server_core/src/tracking/tremor.rs` via
`#[path]`, uses the release's glam 0.30.0, and supplies minimal Pose/DeviceMotion/config data
carriers. It does not compile ALVR settings-schema, serialization, TrackingManager, dashboard,
native audio/network dependencies, or OpenVR FFI. Its success must not be presented as a
successful Windows streamer build or full integration validation.

Numerical coverage: independent position/rotation channel switches; quaternion sign
equivalence (including alternating signs), shortest-path motion across pi, normalization;
9/17-ms alternating sample intervals; finite-difference output velocities with a nontrivial
world/local rotation; zero/backward/long timestamp gaps; explicit reset, nonfinite position,
degenerate quaternion, and reacquisition; tremor attenuation and intentional step response.
Integration tests additionally cover disabled behavior, unaffected headset poses, independent
controllers, missing samples, settings changes, server recenter, and legacy sessions.

## Synthetic measurements

Both channels enabled, position minimum 1.5 Hz / beta 3 Hz/(m/s) / derivative 1 Hz;
rotation minimum 1 Hz / beta 0.5 Hz/(rad/s) / derivative 1 Hz. Measurements use output poses
before velocity cutoffs and prediction.

At 90 samples/second, a 10-second stationary signal had an 8 Hz sinusoid of amplitude 3 mm
in X and 0.02 rad about Y. RMS comparison excludes the first approximately 2 seconds:

| Quantity | Output/input RMS amplitude | Amplitude reduction |
| --- | --- | --- |
| Position | 0.1827 | 81.7% |
| Rotation | 0.1273 | 87.3% |

A separate step from zero to 0.2 m and 0.7 rad reached 90% at 100.0 ms for position and
177.8 ms for rotation, measured from the last baseline sample (first changed sample at
11.1 ms). This is a large intentional step test, not frequency-domain phase delay or an
end-to-end headset latency measurement. The rotation delay is substantial and should be
evaluated carefully; raise minimum cutoff/beta if correction or fast motion feels delayed.
These synthetic results do not predict personal tremor reduction, comfort, or interaction
performance. SteamVR/client prediction and hardware sample timing can change observed results.

## Reproduce the portable tests

The task installed Rust 1.85.0, rustfmt, the WASI target, and Wasmtime locally under
`.toolchain`; that directory and build outputs are gitignored.

```powershell
Set-Location F:\Codex\ALVR
$env:RUSTUP_HOME = 'F:\Codex\ALVR\.toolchain\rustup'
$env:CARGO_HOME = 'F:\Codex\ALVR\.toolchain\cargo'
$env:PATH = "$env:CARGO_HOME\bin;$env:PATH"
$env:CARGO_TARGET_WASM32_WASIP1_RUNNER = 'F:\Codex\ALVR\.toolchain\wasmtime\wasmtime-v30.0.2-x86_64-windows\wasmtime.exe'
cargo test --manifest-path tools/tremor-validation/Cargo.toml --target wasm32-wasip1 --locked --offline -- --nocapture
cargo fmt --all -- --check
cargo fmt --manifest-path tools/tremor-validation/Cargo.toml -- --check
git -c safe.directory=F:/Codex/ALVR diff --check
```

The native build attempt installed the Visual Studio Installer but failed to install compiler
and SDK components. Initial installation and retries with compiler/cache/shared paths on F:
failed with `0x80070070` (insufficient space). Installer prechecks still required 2.69–2.75 GB
on C:, which had roughly 2–2.3 GB available. No user files were deleted. No successful
Windows binary was produced and no installed ALVR was replaced. Free sufficient system-drive
space, complete the prerequisites in `controller-tremor-stabilization.md`, then run native
tests and build checks before using this experimental streamer.

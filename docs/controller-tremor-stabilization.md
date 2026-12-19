# Controller tremor stabilization (ALVR v20.14.1)

Experimental server-only acessibility feature to help people with hand tremors experience 
a stabler controller aiming and interaction.  It is disabled by default. These defaults 
are tuning starting points. Stronger smoothing adds lag. No installed streamer or headset
client is replaced by this work.

## Implementation and compatibility

Base: tag `v20.14.1`, commit `a9f6542fa507a841f40ab4f3fcb531427cd02550`,
branch `tremor-stabilization`. No applicable AGENTS.md was present in this checkout or its
workspace ancestors. Release instructions are in `wiki/Building-From-Source.md`; actual
Windows dependency preparation is in `alvr/xtask/src/dependencies.rs`.

`alvr/server_core/src/tracking/mod.rs::report_device_motions` recenters each motion,
applies controller rotation and position offsets, then applies the new filter before
velocity cutoffs and insertion into timestamped history. The controller setting filters
HAND_LEFT_ID and HAND_RIGHT_ID. Left and right have independent bounded states, with no
allocation in the filter itself. The existing tracking manager still allocates its mapping
and history outside the filter.

Position uses One Euro smoothing: a low-pass velocity estimate determines
`cutoff = minimum_cutoff + beta * speed`; a first-order low-pass filter smooths position.
Rotation uses the quaternion logarithm (scaled axis) of shortest-path quaternion differences,
low-pass filters that angular velocity vector, and uses its magnitude to adapt a normalized
shortest-path SLERP. It never filters Euler angles or quaternion components separately.
For either derivative and pose filter, `alpha = 2*pi*cutoff*dt / (1 + 2*pi*cutoff*dt)`.

Linear velocity is the finite difference of output positions in recentered world coordinates.
Angular velocity is the shortest-path output rotation difference in world coordinates,
converted into the current controller's local coordinates. This follows the tagged server's
existing world-to-controller conversion before FFI and its skeletal quaternion velocity
helper (`Controller.cpp`, `Utils.h`). `server_openvr/src/tracking.rs::to_ffi_motion` passes
these values directly to `Controller.cpp::SetTracking`, which assigns DriverPose_t velocities.
Existing linear and angular velocity cutoffs run **after** velocity reconstruction. They
zero small velocities for prediction; they do not smooth poses. With the group disabled,
or both channel switches off, the old pose/velocity transformation path is preserved.
With either channel on, both velocities are reconstructed from the actual output poses.
On initialization/reset both velocities are zero for that one sample.

Packet `target_timestamp` supplies dt and remains unchanged in history. In this release the
client reports its monotonic poll timestamp in that field, while already predicting controller
poses using `tracker_prediction_offset` (`client_core/src/lib.rs::send_tracking`). Changes
in prediction horizon can therefore affect reconstructed speeds. The server cannot undo
client prediction; SteamVR additionally predicts using submitted velocities and the original
`poseTimeOffset`. Filter delay is not hidden by changing timestamps. Fast acceleration,
prediction, throws, and intermittent packet delivery need actual headset testing.

No packet, protocol identifier, version, client binary, or OpenVR FFI shape changes were made.
The stock v20.14.1 Quest client sends the same packets. The server session schema adds an
optional switch through the existing settings-schema system; SessionConfig::merge_from_json
fills missing fields from defaults. A regression test covers a legacy session without this
field. `alvr/packets/src/lib.rs::StreamConfigPacket` carries the session as a JSON string;
`decode_stream_config` calls `merge_from_json`. The stock client ignores the new field while
extrapolating its own settings schema. Dashboard settings use that existing schema conversion.
Hardware compatibility is source-reviewed, not headset-tested.

## Lifecycle and limitations

Reset occurs on a new streaming TrackingManager (disconnect/reconnect), server recenter,
controller absence in a packet, controller tracking enable changes, skeleton presence changes,
pose offset changes, and stabilization setting changes. Nonpositive, under-10-microsecond,
or over-100-ms intervals initialize directly from the current valid pose. Nonfinite poses
and degenerate quaternions reset and are omitted from history; logging and tracking sinks
skip missing motions safely. Quaternions are normalized. Invalid tuning values bypass
filtering and reset state; dashboard ranges constrain cutoffs to 0.1–20 Hz and beta to 0–20.

**The stock protocol does not carry per-channel tracking-valid flags or a reliable physical
controller/hand source flag.** `client_openxr/src/interaction.rs::get_hand_data` can reuse the
last valid pose while returning a controller motion. The server cannot detect this partial
tracking loss or a mode change invisible in packet contents. Observable absence and skeleton
changes reset, but perfect tracking-loss/reacquisition reset would require a client/protocol
extension. In multimodal tracking, skeleton and physical-controller data can coexist; valid
controller packets are still filtered, and skeleton joints remain unchanged.

## Headset stabilization for recording

Enable **Headset tracking stabilization** under **Settings → Headset** in the ALVR
Dashboard. The headset setting is off by default and applies while streaming. Start
with rotation enabled at 3 Hz. Lower the rotation minimum cutoff for more smoothing
or raise it for a more responsive view. Enable position smoothing if small head
translations are visible in the clip. Turn the setting off again if head movement feels
delayed or uncomfortable.

This setting smooths the headset pose used to render the SteamVR view, including
when capturing the SteamVR mirror or a game window that follows the headset. The
controller setting can be adjusted independently.

## Windows prerequisites and build commands

Use 64-bit Windows, Git, Rust MSVC, Visual Studio 2022 C++ Build Tools (MSVC v143), and a
Windows 10/11 SDK. LLVM/libclang is needed by bindgen. The release's preparation step also
installs zip, unzip, Vulkan SDK, and pkgconfiglite through Chocolatey. It downloads x264
0.164 r3086 and FFmpeg 7.1, even when you build without GPL. Hardware encoding does not
require `--gpl`; use the default non-GPL build below. No Android SDK/NDK is needed.

Run prerequisite installation in an elevated PowerShell. Have several GB free on C: even
if Build Tools is installed on another drive; the Windows SDK and shared components need it.

```powershell
winget install --id Git.Git --exact --source winget
winget install --id Rustlang.Rustup --exact --source winget
winget install --id Microsoft.VisualStudio.2022.BuildTools --exact --source winget --override '--wait --passive --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended'
# Install Chocolatey if it is absent (this runs its official installation script):
Set-ExecutionPolicy Bypass -Scope Process -Force
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Invoke-Expression ((New-Object Net.WebClient).DownloadString('https://community.chocolatey.org/install.ps1'))
choco install zip unzip llvm vulkan-sdk pkgconfiglite -y
```

Open a fresh **Developer PowerShell for VS 2022**, after prerequisites finish, then:

```powershell
Set-Location F:\Codex\ALVR
rustup toolchain install 1.85.0 --profile minimal --component rustfmt
rustup override set 1.85.0
git submodule update --init --checkout --recursive
$env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin'
cargo fmt --all -- --check
cargo test -p alvr_session --locked
cargo test -p alvr_server_core tracking:: --locked -- --nocapture
cargo check -p alvr_dashboard -p alvr_server_openvr --locked
# --for-ci skips Chocolatey auto-install because packages were explicitly installed above.
cargo xtask prepare-deps --platform windows --for-ci
cargo xtask build-streamer --release --keep-config
```

If using the workspace-local Rust installed during this task, set these in that same shell
instead of installing Rust globally or running rustup override:

```powershell
$env:RUSTUP_HOME = 'F:\Codex\ALVR\.toolchain\rustup'
$env:CARGO_HOME = 'F:\Codex\ALVR\.toolchain\cargo'
$env:PATH = "$env:CARGO_HOME\bin;$env:PATH"
```

`build/alvr_streamer_windows` is the package output. `--keep-config` preserves a session
already in that build folder; without it xtask deletes that folder's session during rebuild.
The release's FFmpeg download references a moving `latest` URL. If upstream has removed the
7.1 ZIP, preparation can fail; do not silently substitute a different FFmpeg ABI. The normal
non-GPL Windows build does not link FFmpeg (see `server_openvr/build.rs`), but xtask preparation
still attempts that download. Resolve the pinned dependency separately before using GPL.

## Separate testing and rollback

1. Close SteamVR and both ALVR dashboards. Record your original streamer's folder and the
   registered ALVR driver path (`vrpathreg.exe show` in SteamVR's `bin/win64`). Copy the original
   `session.json` and streamer folder to a safe backup. Keep the stock Quest v20.14.1 client.
2. Copy `build/alvr_streamer_windows` to a separate folder, for example
   `F:\ALVR-Tremor-Test`. Optionally copy the backed-up session into that folder. Run that
   folder's `ALVR Dashboard.exe`. The Installation tab provides the release's driver
   registration controls; register the custom driver folder and remove the original driver
   registration while testing. This changes SteamVR registration, not the original binaries.
   Never run both ALVR drivers/dashboards together. You can inspect registration with
   `vrpathreg.exe show`, and explicitly use `vrpathreg.exe removedriver <old-folder>` then
   `vrpathreg.exe adddriver F:\ALVR-Tremor-Test` if needed.
3. Connect with stabilization disabled and confirm both controllers, headset, buttons,
   triggers, sticks, and skeletons behave normally. Then open Settings → Headset → Controllers
   → Controller tremor stabilization. Enable the group, leave position off, and try rotation
   at minimum 1 Hz, beta 0.5 Hz/(rad/s), derivative cutoff 1 Hz. The group switch bypasses
   immediately on the next tracking packet; every tuning change resets accumulated state.
4. Alternate disabled/enabled in the same quiet aiming task for 20–30 seconds each. Compare
   target wobble and correction delay. Repeat slow grabbing/placing, then fast turns, swings,
   and throws. Check both hands. Increase rotation minimum cutoff toward 1.5–2 Hz or beta
   if intentional motion feels delayed. Reduce minimum cutoff gradually if hold steadiness
   is inadequate; lower values increase delay. Optionally test position at 1.5 Hz, beta
   3 Hz/(m/s), derivative cutoff 1 Hz separately. Keep prediction settings fixed initially.
5. For a diagnostic comparison, try velocity cutoffs at zero to isolate pose filtering from
   SteamVR extrapolation changes, then restore the original 0.05 m/s and 10 degrees/s cutoffs.
   Test controller off/on, temporary loss, recenter, reconnect, and hand-tracking transitions.
6. Roll back by closing SteamVR/custom dashboard, unregistering the custom driver, and
   registering the original folder again. Launch the original streamer. Restore its backed-up
   session.json while the dashboard is closed if needed. Do not overwrite the original with
   the custom session. The original Quest client requires no rollback.

Synthetic results and actual validation status are recorded in `controller-tremor-validation.md`.

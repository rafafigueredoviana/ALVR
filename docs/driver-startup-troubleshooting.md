# Windows driver startup fix

The repeated `0.0.0.0:8082` panic is a port conflict, unrelated to controller tremor
stabilization. On this machine, `netstat` reported Steam PID 4596 as the listener,
and both Steam and vrserver had the same ALVR driver DLL loaded. Steam's
`vrclient_steam.txt` showed failed ALVR watchdog interface probes.

The v20.14.1 driver initialized the server before checking which OpenVR interface
was requested. An unsupported watchdog probe could therefore start ALVR inside
Steam and occupy the ports needed by the actual SteamVR driver. The fix rejects
unsupported interfaces before any initialization. Web server startup also now
uses `try_bind` to report an actionable error instead of panicking.

## Install the rebuilt driver

1. Close ALVR Dashboard and SteamVR, then fully exit Steam from its tray menu.
   Steam must exit to release the old driver and its listening sockets.
2. In PowerShell, back up and replace the installed driver:

   ```powershell
   $driver = 'F:\Codex\ALVR-Tremor-Test\bin\win64\driver_alvr_server.dll'
   Copy-Item -LiteralPath $driver -Destination "$driver.before-startup-fix" -Force
   Copy-Item -LiteralPath 'F:\Codex\ALVR\build\alvr_streamer_windows\bin\win64\driver_alvr_server.dll' -Destination $driver -Force
   ```

3. Reopen Steam, ALVR Dashboard, and SteamVR. Keep port 8082 configured.

The existing session and tremor settings are preserved. The installed driver was
still loaded during validation; a live SteamVR/headset test remains to be done
after replacing it.

## Separate build error: missing libclang

LLVM is installed at `C:\Program Files\LLVM\bin`, which contains `libclang.dll`.
Set this in the shell used to build ALVR:

```powershell
$env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin'
```

To save it for future shells, run:

```powershell
[Environment]::SetEnvironmentVariable('LIBCLANG_PATH', 'C:\Program Files\LLVM\bin', 'User')
```

Restart the terminal or IDE afterward. This build dependency error is separate
from the runtime port conflict.

## Validation on 2026-10-12

- Formatting and diff whitespace checks passed.
- Watchdog/unknown-interface regression test passed without starting the server.
- All seven server-core tracking/tremor tests passed.
- Windows release driver build passed with `LIBCLANG_PATH` set.
- Packaged DLL hash matches the newly built release DLL.

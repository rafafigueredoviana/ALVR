// vrserver looks for a process named "vrcompositor" and reports error 303 if there is none. The name
// comes from the last component of the executed path, so run vrcompositor.real through a symlink with
// the expected name.
#[cfg(target_os = "linux")]
fn create_named_link(launcher_path: &str) -> std::io::Result<std::path::PathBuf> {
    let link_dir = std::path::Path::new(launcher_path).with_file_name("alvr_vrcompositor");
    let link_path = link_dir.join("vrcompositor");
    let target = std::path::Path::new("../vrcompositor.real");

    std::fs::create_dir_all(&link_dir)?;
    if !std::fs::read_link(&link_path).is_ok_and(|path| path == target) {
        std::fs::remove_file(&link_path).ok();
        std::os::unix::fs::symlink(target, &link_path)?;
    }

    // Make sure the link resolves
    std::fs::metadata(&link_path)?;

    Ok(link_path)
}

#[cfg(target_os = "linux")]
fn main() {
    let argv0 = std::env::args().next().unwrap();
    // location of the ALVR vulkan layer manifest
    let layer_path = match std::fs::read_link(&argv0) {
        Ok(path) => path
            .parent()
            .unwrap()
            .join("../../share/vulkan/explicit_layer.d"),
        Err(err) => panic!("Failed to read vrcompositor symlink: {err}"),
    };
    std::env::set_var("VK_LAYER_PATH", layer_path);
    // Vulkan < 1.3.234
    std::env::set_var("VK_INSTANCE_LAYERS", "VK_LAYER_ALVR_capture");
    std::env::set_var("DISABLE_VK_LAYER_VALVE_steam_fossilize_1", "1");
    std::env::set_var("DISABLE_MANGOHUD", "1");
    std::env::set_var("DISABLE_VKBASALT", "1");
    std::env::set_var("DISABLE_OBS_VKCAPTURE", "1");
    // Vulkan >= 1.3.234
    std::env::set_var(
        "VK_LOADER_LAYERS_ENABLE",
        "VK_LAYER_ALVR_capture,VK_LAYER_MESA_device_select",
    );
    std::env::set_var("VK_LOADER_LAYERS_DISABLE", "*");
    if std::env::var("WAYLAND_DISPLAY").is_ok() {
        let drm_lease_shim_path = match std::fs::read_link(&argv0) {
            Ok(path) => path.parent().unwrap().join("alvr_drm_lease_shim.so"),
            Err(err) => panic!("Failed to read vrcompositor symlink: {err}"),
        };
        std::env::set_var("LD_PRELOAD", drm_lease_shim_path);
        std::env::set_var(
            "ALVR_SESSION_JSON",
            alvr_filesystem::filesystem_layout_invalid()
                .session()
                .to_string_lossy()
                .to_string(),
        );
    }

    let real_path = create_named_link(&argv0).unwrap_or_else(|err| {
        println!("Failed to create vrcompositor link: {err}");
        (argv0 + ".real").into()
    });

    let err = exec::execvp(real_path, std::env::args());
    println!("Failed to run vrcompositor {err}");
}

#[cfg(not(target_os = "linux"))]
fn main() {}

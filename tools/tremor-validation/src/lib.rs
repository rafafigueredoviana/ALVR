//! Portable harness compiling the actual server filter source against minimal data carriers.
//! This validates numerical behavior, not ALVR schema/FFI/TrackingManager integration.
extern crate self as alvr_common;
extern crate self as alvr_session;
pub use glam;

#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub orientation: glam::Quat,
    pub position: glam::Vec3,
}

#[derive(Clone, Copy, Default)]
pub struct DeviceMotion {
    pub pose: Pose,
    pub linear_velocity: glam::Vec3,
    pub angular_velocity: glam::Vec3,
}

pub struct PoseStabilizationConfig {
    pub position_enabled: bool,
    pub position_min_cutoff: f32,
    pub position_beta: f32,
    pub position_derivative_cutoff: f32,
    pub rotation_enabled: bool,
    pub rotation_min_cutoff: f32,
    pub rotation_beta: f32,
    pub rotation_derivative_cutoff: f32,
}

#[path = "../../../alvr/server_core/src/tracking/tremor.rs"]
#[cfg(test)]
mod tremor;

//! Controller-only adaptive pose smoothing. Angular velocities leaving this module are local,
//! matching the existing server/OpenVR path; position velocities are in recentered world space.
use alvr_common::{
    glam::{Quat, Vec3},
    DeviceMotion, Pose,
};
use alvr_session::ControllerTremorConfig;
use std::time::Duration;

#[derive(Default)]
pub(super) struct ControllerFilter {
    previous: Option<(Duration, Pose, Pose)>, // timestamp, raw, filtered
    linear_derivative: Vec3,
    angular_derivative: Vec3,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn config() -> ControllerTremorConfig {
        ControllerTremorConfig {
            position_enabled: true,
            position_min_cutoff: 1.5,
            position_beta: 3.0,
            position_derivative_cutoff: 1.0,
            rotation_enabled: true,
            rotation_min_cutoff: 1.0,
            rotation_beta: 0.5,
            rotation_derivative_cutoff: 1.0,
        }
    }
    fn motion(x: f32, angle: f32) -> DeviceMotion {
        DeviceMotion {
            pose: Pose {
                position: Vec3::X * x,
                orientation: Quat::from_rotation_y(angle),
            },
            ..Default::default()
        }
    }
    fn time(t: f32) -> Duration {
        Duration::from_secs_f32(t)
    }

    #[test]
    fn synthetic_attenuation_and_step_delay() {
        let mut filter = ControllerFilter::default();
        let mut input_energy = 0.0;
        let mut position_energy = 0.0;
        let mut rotation_energy = 0.0;
        for i in 0..900 {
            let t = i as f32 / 90.0;
            let wave = (std::f32::consts::TAU * 8.0 * t).sin();
            let out = filter
                .apply(time(t), motion(0.003 * wave, 0.02 * wave), &config())
                .unwrap();
            if i > 180 {
                input_energy += wave * wave;
                position_energy += (out.pose.position.x / 0.003).powi(2);
                rotation_energy += (out.pose.orientation.to_scaled_axis().y / 0.02).powi(2);
            }
        }
        let p_ratio = (position_energy / input_energy).sqrt();
        let r_ratio = (rotation_energy / input_energy).sqrt();
        assert!(p_ratio < 0.35 && r_ratio < 0.3);
        filter.reset();
        filter.apply(time(0.0), motion(0.0, 0.0), &config());
        let mut p_delay = None;
        let mut r_delay = None;
        for i in 1..91 {
            let out = filter
                .apply(time(i as f32 / 90.0), motion(0.2, 0.7), &config())
                .unwrap();
            if out.pose.position.x >= 0.18 && p_delay.is_none() {
                p_delay = Some(i);
            }
            if out.pose.orientation.to_scaled_axis().y >= 0.63 && r_delay.is_none() {
                r_delay = Some(i);
            }
        }
        assert!(p_delay.unwrap() < 25 && r_delay.unwrap() < 35);
        println!("8 Hz RMS ratios: position={p_ratio:.4}, rotation={r_ratio:.4}; 90% step delays: position={:.1} ms, rotation={:.1} ms",
            p_delay.unwrap() as f32 / 90.0 * 1000.0, r_delay.unwrap() as f32 / 90.0 * 1000.0);
    }

    #[test]
    fn sign_equivalence_and_shortest_path() {
        let mut a = ControllerFilter::default();
        let mut b = ControllerFilter::default();
        for i in 0..100 {
            let input = motion(0.0, 3.0 + i as f32 * 0.003);
            let mut opposite = input;
            if i % 2 == 0 {
                opposite.pose.orientation = -opposite.pose.orientation;
            }
            let x = a.apply(time(i as f32 / 90.0), input, &config()).unwrap();
            let y = b.apply(time(i as f32 / 90.0), opposite, &config()).unwrap();
            assert!(x.pose.orientation.dot(y.pose.orientation).abs() > 0.99999);
            assert!(x.angular_velocity.length() < 1.0);
            assert!((x.pose.orientation.length() - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn variable_intervals_and_velocity_frames() {
        let mut filter = ControllerFilter::default();
        let mut previous = filter
            .apply(time(0.0), motion(0.0, 0.7), &config())
            .unwrap();
        let mut t = 0.0;
        for i in 0..100 {
            let dt = if i % 2 == 0 { 0.009 } else { 0.017 };
            let next_t = time(t + dt);
            let actual_dt = (next_t - time(t)).as_secs_f32();
            t += dt;
            let mut input = motion(t, t + 0.7);
            input.pose.orientation = Quat::from_rotation_x(0.6) * input.pose.orientation;
            let out = filter.apply(next_t, input, &config()).unwrap();
            assert!(
                (out.linear_velocity - (out.pose.position - previous.pose.position) / actual_dt)
                    .length()
                    < 1e-4
            );
            let world = rotation_delta(previous.pose.orientation, out.pose.orientation) / actual_dt;
            assert!((out.pose.orientation * out.angular_velocity - world).length() < 1e-4);
            previous = out;
        }
    }

    #[test]
    fn channel_switches_preserve_unsmoothed_pose_channel() {
        for position_enabled in [false, true] {
            let mut config = config();
            config.position_enabled = position_enabled;
            config.rotation_enabled = !position_enabled;
            let mut filter = ControllerFilter::default();
            filter.apply(time(0.0), motion(0.0, 0.0), &config);
            let input = motion(0.1, 0.4);
            let output = filter.apply(time(0.01), input, &config).unwrap();
            if position_enabled {
                assert_eq!(output.pose.orientation, input.pose.orientation);
                assert!(output.pose.position.x < input.pose.position.x);
            } else {
                assert_eq!(output.pose.position, input.pose.position);
                assert!(output.pose.orientation.to_scaled_axis().y < 0.4);
            }
        }
    }

    #[test]
    fn resets_and_invalid_input() {
        let mut filter = ControllerFilter::default();
        for t in [1.0, 1.0, 0.5, 2.0] {
            let out = filter.apply(time(t), motion(t, t), &config()).unwrap();
            assert_eq!(out.pose.position.x, t);
            assert_eq!(out.linear_velocity, Vec3::ZERO);
        }
        for input in [
            motion(f32::NAN, 0.0),
            DeviceMotion {
                pose: Pose {
                    orientation: Quat::from_xyzw(0.0, 0.0, 0.0, 0.0),
                    position: Vec3::ZERO,
                },
                ..Default::default()
            },
        ] {
            assert!(filter.apply(time(2.01), input, &config()).is_none());
            let out = filter
                .apply(time(2.02), motion(3.0, 0.0), &config())
                .unwrap();
            assert_eq!(out.pose.position.x, 3.0);
        }
        filter.reset();
        assert_eq!(
            filter
                .apply(time(2.03), motion(4.0, 0.0), &config())
                .unwrap()
                .pose
                .position
                .x,
            4.0
        );
    }
}

fn alpha(cutoff: f32, dt: f32) -> f32 {
    let x = std::f32::consts::TAU * cutoff * dt;
    x / (1.0 + x)
}

fn rotation_delta(from: Quat, mut to: Quat) -> Vec3 {
    if from.dot(to) < 0.0 {
        to = -to;
    }
    (to * from.conjugate()).normalize().to_scaled_axis()
}

impl ControllerFilter {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn apply(
        &mut self,
        timestamp: Duration,
        mut motion: DeviceMotion,
        config: &ControllerTremorConfig,
    ) -> Option<DeviceMotion> {
        let mut raw = motion.pose;
        let length = raw.orientation.length_squared();
        if !raw.position.is_finite()
            || !raw.orientation.is_finite()
            || !length.is_finite()
            || length < 1e-12
        {
            self.reset();
            return None;
        }
        if [
            config.position_min_cutoff,
            config.rotation_min_cutoff,
            config.position_derivative_cutoff,
            config.rotation_derivative_cutoff,
        ]
        .iter()
        .any(|v| !v.is_finite() || *v < 0.1 || *v > 20.0)
            || [config.position_beta, config.rotation_beta]
                .iter()
                .any(|v| !v.is_finite() || *v < 0.0 || *v > 20.0)
        {
            self.reset();
            return Some(motion);
        }
        raw.orientation = raw.orientation.normalize();
        let dt = self
            .previous
            .and_then(|(ts, _, _)| timestamp.checked_sub(ts))
            .map(|d| d.as_secs_f32())
            .filter(|dt| *dt >= 0.00001 && *dt <= 0.1);
        let Some((dt, (_, previous_raw, previous_filtered))) = dt.zip(self.previous) else {
            self.reset();
            self.previous = Some((timestamp, raw, raw));
            motion.pose = raw;
            motion.linear_velocity = Vec3::ZERO;
            motion.angular_velocity = Vec3::ZERO;
            return Some(motion);
        };
        self.linear_derivative = self.linear_derivative.lerp(
            (raw.position - previous_raw.position) / dt,
            alpha(config.position_derivative_cutoff, dt),
        );
        self.angular_derivative = self.angular_derivative.lerp(
            rotation_delta(previous_raw.orientation, raw.orientation) / dt,
            alpha(config.rotation_derivative_cutoff, dt),
        );
        let mut filtered = raw;
        if config.position_enabled {
            filtered.position = previous_filtered.position.lerp(
                raw.position,
                alpha(
                    config.position_min_cutoff
                        + config.position_beta * self.linear_derivative.length(),
                    dt,
                ),
            );
        }
        if config.rotation_enabled {
            let mut target = raw.orientation;
            if previous_filtered.orientation.dot(target) < 0.0 {
                target = -target;
            }
            filtered.orientation = previous_filtered
                .orientation
                .slerp(
                    target,
                    alpha(
                        config.rotation_min_cutoff
                            + config.rotation_beta * self.angular_derivative.length(),
                        dt,
                    ),
                )
                .normalize();
        }
        motion.pose = filtered;
        // Derive both velocities, including the unfiltered channel: neither contains stale raw
        // velocity or a lever-arm term evaluated with a different orientation.
        motion.linear_velocity = (filtered.position - previous_filtered.position) / dt;
        motion.angular_velocity = filtered.orientation.conjugate()
            * (rotation_delta(previous_filtered.orientation, filtered.orientation) / dt);
        if !motion.linear_velocity.is_finite() || !motion.angular_velocity.is_finite() {
            self.reset();
            return None;
        }
        self.previous = Some((timestamp, raw, filtered));
        Some(motion)
    }
}

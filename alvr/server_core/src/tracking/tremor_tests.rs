use super::*;

fn headset(enabled: bool) -> HeadsetConfig {
    let mut settings = alvr_session::SessionConfig::default().to_settings();
    let Switch::Enabled(c) = &mut settings.headset.controllers else {
        panic!()
    };
    c.left_controller_position_offset = [0.0; 3];
    c.left_controller_rotation_offset = [0.0; 3];
    c.linear_velocity_cutoff = 0.0;
    c.angular_velocity_cutoff = 0.0;
    if enabled {
        c.tremor_stabilization = Switch::Enabled(PoseStabilizationConfig {
            position_enabled: true,
            position_min_cutoff: 1.5,
            position_beta: 3.0,
            position_derivative_cutoff: 1.0,
            rotation_enabled: true,
            rotation_min_cutoff: 1.0,
            rotation_beta: 0.5,
            rotation_derivative_cutoff: 1.0,
        });
    }
    settings.headset
}

#[test]
fn disabled_keeps_original_motion_and_head_is_untouched() {
    for enabled in [false, true] {
        let mut manager = TrackingManager::new(16);
        let input = DeviceMotion {
            pose: Pose {
                position: Vec3::X,
                orientation: Quat::from_rotation_y(0.8),
            },
            linear_velocity: Vec3::X,
            angular_velocity: Vec3::Z,
        };
        let cfg = headset(enabled);
        let timestamp = Duration::from_secs(1);
        manager.report_device_motions(
            &cfg,
            timestamp,
            &[(*HEAD_ID, input), (*HAND_LEFT_ID, input)],
        );
        let head = manager.get_device_motion(*HEAD_ID, timestamp).unwrap();
        assert_eq!(head.pose.position, input.pose.position);
        assert_eq!(head.linear_velocity, input.linear_velocity);
        if !enabled {
            let hand = manager.get_device_motion(*HAND_LEFT_ID, timestamp).unwrap();
            assert_eq!(hand.pose.position, input.pose.position);
            assert_eq!(hand.pose.orientation, input.pose.orientation);
            assert_eq!(hand.linear_velocity, input.linear_velocity);
            assert_eq!(
                hand.angular_velocity,
                input.pose.orientation.conjugate() * input.angular_velocity
            );
        }
    }
}

#[test]
fn headset_stabilization_reduces_rotation_jitter_independently() {
    let mut session = alvr_session::SessionConfig::default();
    session
        .session_settings
        .headset
        .tracking_stabilization
        .enabled = true;
    let mut cfg = session.to_settings().headset;
    cfg.controllers = headset(false).controllers;
    let controller = DeviceMotion {
        pose: Pose {
            position: Vec3::Y,
            orientation: Quat::from_rotation_y(0.5),
        },
        ..Default::default()
    };
    let mut manager = TrackingManager::new(16);
    let mut raw_energy = 0.0;
    let mut filtered_energy = 0.0;

    for frame in 0..180 {
        let time = frame as f32 / 90.0;
        let timestamp = Duration::from_secs_f32(time);
        let angle = 0.02 * (std::f32::consts::TAU * 8.0 * time).sin();
        let head = DeviceMotion {
            pose: Pose {
                orientation: Quat::from_rotation_y(angle),
                position: Vec3::X * angle,
            },
            ..Default::default()
        };
        let mut hand = controller;
        hand.pose.orientation = Quat::from_rotation_y(0.5 - angle);
        manager.report_device_motions(&cfg, timestamp, &[(*HEAD_ID, head), (*HAND_LEFT_ID, hand)]);

        let tracked_head = manager.get_device_motion(*HEAD_ID, timestamp).unwrap();
        assert_eq!(tracked_head.pose.position, head.pose.position);
        let tracked_hand = manager.get_device_motion(*HAND_LEFT_ID, timestamp).unwrap();
        assert_eq!(tracked_hand.pose.orientation, hand.pose.orientation);
        raw_energy += angle.powi(2);
        filtered_energy += tracked_head.pose.orientation.to_scaled_axis().y.powi(2);
    }
    assert!(filtered_energy < raw_energy * 0.25);

    let timestamp = Duration::from_secs(2);
    let head = DeviceMotion {
        pose: controller.pose,
        ..Default::default()
    };
    cfg.tracking_stabilization = Switch::Disabled;
    manager.report_device_motions(&cfg, timestamp, &[(*HEAD_ID, head)]);
    assert_eq!(
        manager
            .get_device_motion(*HEAD_ID, timestamp)
            .unwrap()
            .pose
            .orientation,
        head.pose.orientation
    );
}

#[test]
fn headset_stabilization_resets_after_tracking_loss_and_recenter() {
    let mut session = alvr_session::SessionConfig::default();
    let stabilization = &mut session.session_settings.headset.tracking_stabilization;
    stabilization.enabled = true;
    stabilization.content.position_enabled = true;
    let cfg = session.to_settings().headset;
    let mut manager = TrackingManager::new(16);
    let sample = |x| DeviceMotion {
        pose: Pose {
            position: Vec3::X * x,
            ..Default::default()
        },
        ..Default::default()
    };
    let head_position = |manager: &TrackingManager, time| {
        manager
            .get_device_motion(*HEAD_ID, time)
            .unwrap()
            .pose
            .position
    };

    manager.report_device_motions(&cfg, Duration::ZERO, &[(*HEAD_ID, sample(0.0))]);
    let timestamp = Duration::from_millis(10);
    manager.report_device_motions(&cfg, timestamp, &[(*HEAD_ID, sample(0.1))]);
    assert!(head_position(&manager, timestamp).x < 0.1);

    manager.report_device_motions(&cfg, Duration::from_millis(20), &[]);
    assert!(manager.get_device_motion(*HEAD_ID, timestamp).is_none());
    let timestamp = Duration::from_millis(30);
    manager.report_device_motions(&cfg, timestamp, &[(*HEAD_ID, sample(1.0))]);
    assert_eq!(head_position(&manager, timestamp), Vec3::X);

    manager.recenter(
        PositionRecenteringMode::LocalFloor,
        RotationRecenteringMode::Disabled,
    );
    let timestamp = Duration::from_millis(40);
    manager.report_device_motions(&cfg, timestamp, &[(*HEAD_ID, sample(1.0))]);
    assert_eq!(head_position(&manager, timestamp), Vec3::ZERO);
}

#[test]
fn independent_hands_missing_samples_settings_and_recenter_reset() {
    let mut manager = TrackingManager::new(16);
    let mut cfg = headset(true);
    let sample = |x| DeviceMotion {
        pose: Pose {
            position: Vec3::X * x,
            ..Default::default()
        },
        ..Default::default()
    };
    manager.report_device_motions(
        &cfg,
        Duration::from_secs(1),
        &[(*HAND_LEFT_ID, sample(0.0)), (*HAND_RIGHT_ID, sample(10.0))],
    );
    let timestamp = Duration::from_millis(1010);
    manager.report_device_motions(
        &cfg,
        timestamp,
        &[(*HAND_LEFT_ID, sample(1.0)), (*HAND_RIGHT_ID, sample(10.0))],
    );
    assert!(
        manager
            .get_device_motion(*HAND_LEFT_ID, timestamp)
            .unwrap()
            .pose
            .position
            .x
            < 1.0
    );
    assert_eq!(
        manager
            .get_device_motion(*HAND_RIGHT_ID, timestamp)
            .unwrap()
            .pose
            .position
            .x,
        10.0
    );
    manager.report_device_motions(&cfg, Duration::from_millis(1020), &[]);
    assert!(manager
        .get_device_motion(*HAND_LEFT_ID, timestamp)
        .is_none());
    let timestamp = Duration::from_millis(1030);
    manager.report_device_motions(&cfg, timestamp, &[(*HAND_LEFT_ID, sample(2.0))]);
    assert_eq!(
        manager
            .get_device_motion(*HAND_LEFT_ID, timestamp)
            .unwrap()
            .pose
            .position
            .x,
        2.0
    );
    if let Switch::Enabled(c) = &mut cfg.controllers {
        if let Switch::Enabled(t) = &mut c.tremor_stabilization {
            t.rotation_beta = 0.8;
        }
    }
    let timestamp = Duration::from_millis(1040);
    manager.report_device_motions(&cfg, timestamp, &[(*HAND_LEFT_ID, sample(3.0))]);
    assert_eq!(
        manager
            .get_device_motion(*HAND_LEFT_ID, timestamp)
            .unwrap()
            .pose
            .position
            .x,
        3.0
    );
    manager.recenter(
        PositionRecenteringMode::Disabled,
        RotationRecenteringMode::Disabled,
    );
    let timestamp = Duration::from_millis(1050);
    manager.report_device_motions(&cfg, timestamp, &[(*HAND_LEFT_ID, sample(4.0))]);
    assert_eq!(
        manager
            .get_device_motion(*HAND_LEFT_ID, timestamp)
            .unwrap()
            .pose
            .position
            .x,
        4.0
    );
}

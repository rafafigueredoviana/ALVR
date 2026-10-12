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
        c.tremor_stabilization = Switch::Enabled(alvr_session::ControllerTremorConfig {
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

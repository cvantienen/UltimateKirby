//! Host-only Cargo tests; no Skyline dependencies, NRO build, or console needed.
#[path = "../src/configuration.rs"]
mod configuration;
#[path = "../src/menu.rs"]
mod menu;
#[path = "../src/observation.rs"]
mod observation;
#[path = "../src/protocol.rs"]
mod protocol;
#[path = "../src/settings_storage.rs"]
mod settings_storage;
#[path = "../src/transport.rs"]
mod transport;
use std::{net::UdpSocket, time::Duration};
include!("widget_gallery_tests.rs");

/// Produces a valid desktop message for protocol and actual UDP tests.
/// Beginner explanation: this substitutes for the dashboard without needing a Switch.
fn computer_message(sequence_number: u64) -> protocol::DiagnosticDatagram {
    protocol::DiagnosticDatagram {
        sender_session_identifier: 99,
        sender_packet_sequence_number: sequence_number,
        sender_monotonic_timestamp_microseconds: 1234,
        acknowledged_peer_packet_sequence_number: 0,
        echoed_peer_monotonic_timestamp_microseconds: 0,
        sender_received_packet_count: 0,
        example_application_value: 123,
    }
}

/// Wrong-size/version/direction messages cannot become valid diagnostic measurements.
#[test]
fn protocol_rejects_malformed_and_wrong_direction_messages() {
    let valid_message = computer_message(1);
    let valid_bytes = valid_message.encode(protocol::COMPUTER_SENDER_ROLE);
    let encoded_hexadecimal = valid_bytes
        .iter()
        .map(|byte_value| format!("{byte_value:02x}"))
        .collect::<String>();
    assert_eq!(
        encoded_hexadecimal,
        concat!(
            "41534d5301010000",
            "0000000000000063",
            "0000000000000001",
            "00000000000004d2",
            "0000000000000000",
            "0000000000000000",
            "0000000000000000",
            "000000000000007b"
        )
    );
    assert_eq!(
        protocol::DiagnosticDatagram::decode(&valid_bytes, protocol::COMPUTER_SENDER_ROLE),
        Some(valid_message)
    );
    for corrupted_byte_index in [0, 4, 5, 6] {
        let mut corrupted_bytes = valid_bytes;
        corrupted_bytes[corrupted_byte_index] ^= 8;
        assert!(protocol::DiagnosticDatagram::decode(
            &corrupted_bytes,
            protocol::COMPUTER_SENDER_ROLE
        )
        .is_none());
    }
    assert!(protocol::DiagnosticDatagram::decode(
        &valid_bytes[..63],
        protocol::COMPUTER_SENDER_ROLE
    )
    .is_none());
    assert!(
        protocol::DiagnosticDatagram::decode(&[0; 65], protocol::COMPUTER_SENDER_ROLE).is_none()
    );
    assert!(
        protocol::DiagnosticDatagram::decode(&valid_bytes, protocol::SWITCH_SENDER_ROLE).is_none()
    );
    let mut zero_session = valid_message;
    zero_session.sender_session_identifier = 0;
    assert!(protocol::DiagnosticDatagram::decode(&zero_session.encode(1), 1).is_none());
}

/// Matches the desktop decoder's golden packet, including signed native IDs and float byte order.
#[test]
fn fighter_observation_wire_format_and_invalid_native_values() {
    let sample = observation::FighterObservation {
        player_entry_identifier: 0,
        fighter_object_identifier: 7,
        fighter_kind: 6,
        status_kind: -1,
        situation_kind: 2,
        position_x: -10.0,
        position_y: 20.0,
        facing_direction: -1.0,
        damage_percent: 12.5,
        animation_frame: 3.0,
        motion_identifier: 0x123456789a,
        remaining_stocks: Some(3),
        velocity_x: 1.0,
        velocity_y: -2.0,
    };
    assert!(sample.is_valid());
    let bytes = protocol::encode_fighter_observation(sample, 99, 1, 1000);
    let hexadecimal = bytes
        .iter()
        .map(|value| format!("{value:02x}"))
        .collect::<String>();
    assert_eq!(
        hexadecimal,
        concat!(
            "41534f4202020000",
            "0000000000000063",
            "0000000000000001",
            "00000000000003e8",
            "000000000000000700000006ffffffff00000002",
            "c120000041a00000bf8000004148000040400000",
            "000000123456789a000000033f800000c0000000",
            "000000000000000000000000"
        )
    );
    assert!(!observation::FighterObservation {
        position_x: f32::NAN,
        ..sample
    }
    .is_valid());
    assert!(!observation::FighterObservation {
        player_entry_identifier: 8,
        ..sample
    }
    .is_valid());
}

/// Invalid settings fail atomically rather than creating unsafe scheduling intervals.
#[test]
fn configuration_rejects_invalid_rates_duplicate_names_and_unknown_settings() {
    for invalid_configuration in [
        "outgoing_packets_per_second=0",
        "outgoing_packets_per_second=1001",
        "overlay_controller_player_index=8",
        "fighter=kirby",
        "example_application_value=1\nexample_application_value=2",
    ] {
        assert!(configuration::TransportConfiguration::parse(invalid_configuration).is_err());
    }
    let parsed_configuration = configuration::TransportConfiguration::parse("# comment\noutgoing_packets_per_second=1000\nexample_application_value=9223372036854775807").unwrap();
    assert_eq!(
        parsed_configuration.outgoing_packet_interval(),
        Duration::from_millis(1)
    );
    assert_eq!(
        parsed_configuration.example_application_value,
        i64::MAX as u64
    );
}

/// Exercises genuine two-way datagrams, continuous sends, malformed traffic, timing, and restart.
#[test]
fn actual_udp_stream_continues_without_requests_and_recovers_after_desktop_restart() {
    let switch_test_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    switch_test_socket.set_nonblocking(true).unwrap();
    // Use the real fixed computer port; an occupied port fails instead of silently changing semantics.
    let computer_test_socket = UdpSocket::bind("127.0.0.1:4245").unwrap();
    computer_test_socket
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    let mut transport_worker =
        transport::TransportWorker::new(configuration::TransportConfiguration::default());
    let switch_address = switch_test_socket.local_addr().unwrap();
    computer_test_socket
        .send_to(&computer_message(1).encode(1), switch_address)
        .unwrap();
    std::thread::sleep(Duration::from_millis(5));
    transport_worker.pump(&switch_test_socket).unwrap();
    assert_eq!(transport_worker.metrics.rejected_packet_count, 1);
    assert_eq!(
        transport_worker.metrics.accepted_received_packet_count, 0,
        "production rejects loopback"
    );
    transport_worker.allow_loopback_test_peer = true;
    computer_test_socket
        .send_to(&computer_message(1).encode(1), switch_address)
        .unwrap();
    std::thread::sleep(Duration::from_millis(12));
    transport_worker.pump(&switch_test_socket).unwrap();
    let mut reply_bytes = [0; 65];
    let (reply_length, _) = computer_test_socket.recv_from(&mut reply_bytes).unwrap();
    let first_reply =
        protocol::DiagnosticDatagram::decode(&reply_bytes[..reply_length], 2).unwrap();
    assert_eq!(first_reply.acknowledged_peer_packet_sequence_number, 1);
    assert_eq!(first_reply.example_application_value, 42);
    std::thread::sleep(Duration::from_millis(12));
    transport_worker.pump(&switch_test_socket).unwrap();
    let (reply_length, _) = computer_test_socket.recv_from(&mut reply_bytes).unwrap();
    let (reply_length, _) = if &reply_bytes[..4] == b"ASCT" {
        computer_test_socket.recv_from(&mut reply_bytes).unwrap()
    } else {
        (reply_length, switch_address)
    };
    let second_reply =
        protocol::DiagnosticDatagram::decode(&reply_bytes[..reply_length], 2).unwrap();
    assert!(second_reply.sender_packet_sequence_number > first_reply.sender_packet_sequence_number);
    let mut acknowledgement_message = computer_message(3);
    acknowledgement_message.acknowledged_peer_packet_sequence_number =
        second_reply.sender_packet_sequence_number;
    acknowledgement_message.echoed_peer_monotonic_timestamp_microseconds =
        second_reply.sender_monotonic_timestamp_microseconds;
    computer_test_socket
        .send_to(&acknowledgement_message.encode(1), switch_address)
        .unwrap();
    computer_test_socket
        .send_to(&[0; 65], switch_address)
        .unwrap();
    for _ in 0..5 {
        std::thread::sleep(Duration::from_millis(2));
        transport_worker.pump(&switch_test_socket).unwrap();
    }
    assert!(transport_worker
        .metrics
        .latest_round_trip_milliseconds
        .is_some());
    assert_eq!(transport_worker.metrics.observed_sequence_gap_count, 1);
    assert_eq!(transport_worker.metrics.rejected_packet_count, 2);
    let mut restarted_message = computer_message(1);
    restarted_message.sender_session_identifier = 100;
    computer_test_socket
        .send_to(&restarted_message.encode(1), switch_address)
        .unwrap();
    std::thread::sleep(Duration::from_millis(5));
    transport_worker.pump(&switch_test_socket).unwrap();
    assert!(transport_worker
        .metrics
        .latest_round_trip_milliseconds
        .is_none());
    std::thread::sleep(Duration::from_millis(3050));
    transport_worker.pump(&switch_test_socket).unwrap();
    assert!(transport_worker.metrics.active_computer_address.is_none());
    computer_test_socket
        .send_to(&computer_message(1).encode(1), switch_address)
        .unwrap();
    std::thread::sleep(Duration::from_millis(5));
    transport_worker.pump(&switch_test_socket).unwrap();
    assert!(transport_worker.metrics.active_computer_address.is_some());

    // Drain diagnostics before exercising the additional observation stream.
    computer_test_socket.set_nonblocking(true).unwrap();
    while computer_test_socket.recv_from(&mut reply_bytes).is_ok() {}
    computer_test_socket.set_nonblocking(false).unwrap();
    let sample = observation::FighterObservation {
        player_entry_identifier: 0,
        fighter_object_identifier: 7,
        fighter_kind: 6,
        status_kind: 0,
        situation_kind: 0,
        position_x: 1.0,
        position_y: 2.0,
        facing_direction: 1.0,
        damage_percent: 12.5,
        animation_frame: 3.0,
        motion_identifier: 0,
        remaining_stocks: None,
        velocity_x: 0.0,
        velocity_y: 0.0,
    };
    observation::FIGHTER_OBSERVATIONS.lock().unwrap()[0] =
        Some(observation::TimedFighterObservation {
            observation: sample,
            sample_sequence_number: 1,
            sampled_instant: std::time::Instant::now(),
        });
    std::thread::sleep(Duration::from_millis(12));
    transport_worker.pump(&switch_test_socket).unwrap();
    let mut observation_bytes = [0; 104];
    let (length, _) = computer_test_socket
        .recv_from(&mut observation_bytes)
        .unwrap();
    assert_eq!(length, 64, "diagnostics remain first and unchanged");
    let (length, _) = computer_test_socket
        .recv_from(&mut observation_bytes)
        .unwrap();
    assert_eq!(length, 64);
    assert_eq!(&observation_bytes[..4], b"ASCT");
    let (length, _) = computer_test_socket
        .recv_from(&mut observation_bytes)
        .unwrap();
    assert_eq!(length, 104);
    assert_eq!(&observation_bytes[..4], b"ASOB");
    assert_eq!(
        u32::from_be_bytes(observation_bytes[36..40].try_into().unwrap()),
        7
    );
    std::thread::sleep(Duration::from_millis(12));
    transport_worker.pump(&switch_test_socket).unwrap();
    computer_test_socket
        .recv_from(&mut observation_bytes)
        .unwrap();
    computer_test_socket
        .recv_from(&mut observation_bytes)
        .unwrap();
    assert!(
        computer_test_socket
            .recv_from(&mut observation_bytes)
            .is_err(),
        "unchanged sample is not resent"
    );
    observation::FIGHTER_OBSERVATIONS.lock().unwrap()[0] =
        Some(observation::TimedFighterObservation {
            observation: sample,
            sample_sequence_number: 2,
            sampled_instant: std::time::Instant::now() - Duration::from_millis(300),
        });
    transport_worker.pump(&switch_test_socket).unwrap();
    computer_test_socket
        .recv_from(&mut observation_bytes)
        .unwrap();
    computer_test_socket
        .recv_from(&mut observation_bytes)
        .unwrap();
    assert!(
        computer_test_socket
            .recv_from(&mut observation_bytes)
            .is_err(),
        "expired sample is not sent"
    );
    observation::FIGHTER_OBSERVATIONS.lock().unwrap().fill(None);
}

#[test]
fn toml_menu_settings_roundtrip_navigation_and_atomic_save() {
    let configuration = configuration::TransportConfiguration::parse(
        "outgoing_packets_per_second = 125\n[menu]\nwidth = 720.0\nopacity = 0.75\n",
    )
    .unwrap();
    assert_eq!(configuration.menu.width, 720.0);
    assert_eq!(
        configuration::TransportConfiguration::parse(&configuration.to_toml().unwrap()).unwrap(),
        configuration
    );
    for text in [
        "[menu]\nopacity = nan",
        "[menu]\nwidth = 3.0",
        "[menu]\nunknown = 1",
        "[menu]\nwidth=600.0\nwidth=700.0",
    ] {
        assert!(configuration::TransportConfiguration::parse(text).is_err());
    }
    let maximum_example = configuration::TransportConfiguration {
        example_application_value: u64::MAX,
        ..configuration
    };
    assert_eq!(
        configuration::TransportConfiguration::parse(&maximum_example.to_toml().unwrap()).unwrap(),
        maximum_example
    );
    let mut state = menu::MenuState::new(configuration);
    state.navigate(menu::MINUS);
    assert!(!state.visible);
    state.navigate(menu::MINUS);
    assert!(!state.visible, "held Minus does not retoggle");
    state.navigate(0);
    state.navigate(menu::MINUS);
    assert!(state.visible);
    for _ in 0..3 {
        state.navigate(0);
        state.navigate(menu::RIGHT_STICK_PRESS);
    }
    assert_eq!(state.page, 3);
    state.navigate(0);
    state.navigate(menu::RIGHT);
    assert_eq!(state.configuration.menu.width, 740.0);
    state.navigate(menu::RIGHT);
    assert_eq!(state.configuration.menu.width, 740.0);
    for _ in 0..7 {
        state.navigate(0);
        state.navigate(menu::DOWN);
    }
    state.navigate(0);
    assert!(state.navigate(menu::RIGHT));
    let directory = std::env::temp_dir().join(format!("autosmash-settings-{}", std::process::id()));
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("config.toml");
    std::fs::write(&path, "old configuration").unwrap();
    settings_storage::save_configuration(&path, state.configuration).unwrap();
    assert_eq!(
        configuration::TransportConfiguration::parse(&std::fs::read_to_string(&path).unwrap())
            .unwrap(),
        state.configuration
    );
    let pending = path.with_extension("toml.pending");
    std::fs::write(&pending, "not owned by save").unwrap();
    assert!(settings_storage::save_configuration(&path, configuration).is_err());
    assert_eq!(
        std::fs::read_to_string(&pending).unwrap(),
        "not owned by save"
    );
    std::fs::remove_dir_all(directory).unwrap();
}

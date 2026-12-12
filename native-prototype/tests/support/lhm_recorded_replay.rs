// Included only inside the generated consumer's cfg(test) module.
// No global collector state, OS handles, bridge process, timer sleeps or hardware calls.
const RECORDED_JIT: &str = include_str!("../fixtures/jit-bridge-20261212.jsonl");

#[test]
fn recorded_jit_samples_round_trip_into_native_consumer() {
    let mut state = LhmState::new();
    state.h_process = 1; // In-memory sentinel, never passed to any OS function.
    state.driver_missing = true;
    state.last_bridge_error = Some("PAWNIO_NOT_INSTALLED".into());
    let start = state.last_update;
    let lines: Vec<_> = RECORDED_JIT.lines().collect();
    assert_eq!(lines.len(), 22);
    let mut samples = 0;
    for (index, line) in lines.iter().enumerate() {
        // Synthetic receive instants, NOT measurements of original pipe delivery.
        let now = start + Duration::from_millis(index as u64 * 1250);
        let message = parse_bridge_message(line).expect("recorded protocol rejected");
        if index == 0 {
            assert!(matches!(message, BridgeMessage::Initializing));
            apply_bridge_message(&mut state, message, now);
            assert!(state.driver_missing);
            assert!(state.snapshot.is_none());
            assert_eq!(state.last_update, start);
            continue;
        }
        assert!(matches!(message, BridgeMessage::Sample(_)));
        let json: serde_json::Value = serde_json::from_str(line).unwrap();
        apply_bridge_message(&mut state, message, now);
        let snapshot = fresh_snapshot(&state, now).expect("live sample unavailable");
        assert_eq!(snapshot.cpu_temp, Some(json["cpu_temp"].as_f64().unwrap() as f32));
        assert_eq!(snapshot.gpu_temp, Some(json["gpu_temp"].as_f64().unwrap() as f32));
        assert_eq!(snapshot.cpu_power, Some(json["cpu_power"].as_f64().unwrap() as f32));
        assert_eq!(snapshot.mb_temp, None);
        assert_eq!(snapshot.igpu_power, None); // unavailable never becomes zero
        assert_eq!(state.last_update, now);
        assert_eq!(state.last_message, now);
        assert!(!state.driver_missing);
        assert!(state.last_bridge_error.is_none());
        samples += 1;
    }
    assert_eq!(samples, 21);
}

#[test]
fn recorded_jit_sample_expiry_uses_receive_instant_not_wire_timestamp() {
    let line = RECORDED_JIT.lines().nth(1).unwrap();
    for timestamp in [0_u64, 1, 1_797_069_988_804, u64::MAX] {
        let mut json: serde_json::Value = serde_json::from_str(line).unwrap();
        json["timestamp"] = serde_json::json!(timestamp);
        let mut state = LhmState::new();
        state.h_process = 1;
        let received = state.last_update + Duration::from_secs(10);
        apply_bridge_message(&mut state, parse_bridge_message(&json.to_string()).unwrap(), received);
        assert_eq!(state.last_update, received);
        assert!(fresh_snapshot(&state, received + Duration::from_secs(3)).is_some());
        assert!(fresh_snapshot(&state, received + Duration::from_millis(3001)).is_none());
        assert!(!bridge_communication_expired(&state, received + Duration::from_secs(60)));
        assert!(bridge_communication_expired(&state, received + Duration::from_millis(60001)));
        state.h_process = 0; // simulate dead stream; not an actual EOF/handle integration test
        assert!(fresh_snapshot(&state, received).is_none());
    }
}

#[test]
fn recorded_jit_mutations_do_not_replace_missing_fields_with_plausible_data() {
    let source: serde_json::Value = serde_json::from_str(RECORDED_JIT.lines().nth(1).unwrap()).unwrap();
    for field in ["cpu_temp", "gpu_temp", "mb_temp", "cpu_power", "igpu_power", "timestamp"] {
        let mut changed = source.clone();
        changed.as_object_mut().unwrap().remove(field);
        assert!(parse_bridge_message(&changed.to_string()).is_none(), "accepted missing {field}");
    }
    let mut changed = source.clone();
    changed["protocol_version"] = serde_json::json!(2);
    assert!(parse_bridge_message(&changed.to_string()).is_none());
    changed = source;
    for key in SENSOR_KEYS { changed[key] = serde_json::Value::Null; }
    let mut state = LhmState::new();
    state.h_process = 1;
    let received = state.last_update;
    apply_bridge_message(&mut state, parse_bridge_message(RECORDED_JIT.lines().nth(1).unwrap()).unwrap(), received);
    apply_bridge_message(&mut state, parse_bridge_message(&changed.to_string()).unwrap(), received + Duration::from_secs(1));
    assert_eq!(state.last_update, received);
    assert_eq!(state.last_message, received + Duration::from_secs(1));
    let snapshot = state.snapshot.as_ref().unwrap();
    assert!(snapshot.cpu_temp.is_none() && snapshot.gpu_temp.is_none());
    assert!(snapshot.cpu_power.is_none() && snapshot.igpu_power.is_none());
}

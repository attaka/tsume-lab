use serde_json::Value;
use std::process::Command;

const TOYBOX: &str = "3sks3/9/4+P4/9/9/+B8/9/9/9 b S2rb4gs4n4l17p 1";

#[test]
fn cli_reports_a_verified_bound_without_claiming_shortest_or_work_value() {
    let output = Command::new(env!("CARGO_BIN_EXE_rt-native"))
        .arg(TOYBOX)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["input_sfen"], TOYBOX);
    assert_eq!(report["model"], "L0_unit_cost_initial_history_root_only");
    assert_eq!(report["defender_hand"], "explicit");
    assert_eq!(report["repetition_count"], 4);
    assert_eq!(report["search_status"], "mate");
    assert_eq!(report["forced_mate"], "proved");
    assert_eq!(report["shortest"], "unknown");
    assert_eq!(report["work_judgment"], "unknown");
    assert_eq!(report["proof"]["upper_bound"], 3);
    let pv = report["proof"]["pv"].as_array().unwrap();
    assert_eq!(pv[0], "9f5b");
    assert!(pv[1..] == ["6a5b", "S*6b"] || pv[1..] == ["4a5b", "S*4b"]);
    assert!(report["stop_reason"].is_null());
}

#[test]
fn cli_rejects_bad_input_without_emitting_a_report() {
    for args in [
        vec![],
        vec!["not sfen"],
        vec!["3sks3/9/4+P4/9/9/+B8/9/9/9 b S2rb4gs4n4l17p 1 excess"],
        vec!["3sks3/9/4+P4/9/9/+B8/9/9/9 b S2rb4gs4n4l17p 0"],
        vec!["3sks3/9/4+P4/9/9/+B8/9/9/9 b S2 1"],
        vec!["3sks3/9/4+P4/9/9/+B8/9/9/9 b 0P 1"],
        vec!["3sks3/9/4+P4/9/9/+B8/9/9/9+ b S 1"],
        vec!["3sks3/9/4+P4/9/9/+B8/9/9/9 b S +1"],
        vec![TOYBOX, "60001"],
        vec![TOYBOX, "--typo"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_rt-native"))
            .args(&args)
            .output()
            .unwrap();
        assert!(!output.status.success(), "accepted {args:?}");
        assert!(output.stdout.is_empty(), "emitted JSON for {args:?}");
        assert!(!output.stderr.is_empty(), "missing diagnostic for {args:?}");
    }
}

use azuria_core::health::Report;

#[test]
fn an_empty_report_is_not_a_success() {
    assert!(!Report::new().passed());
}

#[test]
fn one_failure_fails_the_report() {
    let mut report = Report::new();
    report.check("a", true, "").check("b", false, "cassé").check("c", true, "");
    assert!(!report.passed());
    assert_eq!(report.checks().len(), 3);
}

#[test]
fn equal_records_both_values() {
    let mut report = Report::new();
    report.equal("version", "0.1.0", "0.2.0");
    let check = &report.checks()[0];
    assert!(!check.ok);
    assert!(check.detail.contains("0.1.0") && check.detail.contains("0.2.0"), "{}", check.detail);
}

#[test]
fn json_carries_the_verdict_the_version_and_every_check() {
    let mut report = Report::new();
    report.check("qml", true, "chargé « Main »").equal("version", azuria_core::version(), azuria_core::version());
    let json: serde_json::Value = serde_json::from_str(&report.to_json()).unwrap();
    assert_eq!(json["passed"], true);
    assert_eq!(json["version"], azuria_core::version());
    assert_eq!(json["checks"].as_array().unwrap().len(), 2);
    assert_eq!(json["checks"][0]["detail"], "chargé « Main »");
}

#[test]
fn version_matches_the_workspace() {
    assert_eq!(azuria_core::version(), env!("CARGO_PKG_VERSION"));
}

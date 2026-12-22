use azuria_core::health::Report;
use azuria_core::tokens::{Rgb, Tokens, contrast};
use serde_json::Value;

const SHIPPED: &str = include_str!("../../ui/tokens.json");

fn failures(tokens: &Tokens) -> Vec<String> {
    let mut report = Report::new();
    tokens.check_rules(&mut report);
    report.checks().iter().filter(|c| !c.ok).map(|c| format!("{} ({})", c.name, c.detail)).collect()
}

/// Les jetons livrés, avec une valeur remplacée.
fn shipped_with(path: &str, value: Value) -> Tokens {
    let mut root: Value = serde_json::from_str(SHIPPED).unwrap();
    let mut slot = &mut root;
    for key in path.split('.') {
        slot = slot.get_mut(key).unwrap();
    }
    *slot = value;
    Tokens::parse(&root.to_string()).unwrap()
}

#[test]
fn the_shipped_tokens_follow_every_rule() {
    let tokens = Tokens::parse(SHIPPED).unwrap();
    assert_eq!(failures(&tokens), Vec::<String>::new());
}

#[test]
fn wcag_contrast_matches_known_values() {
    assert!((contrast(Rgb(0, 0, 0), Rgb(255, 255, 255)) - 21.0).abs() < 1e-9);
    assert!((contrast(Rgb(119, 119, 119), Rgb(255, 255, 255)) - 4.48).abs() < 0.01);
    assert_eq!(contrast(Rgb(20, 24, 30), Rgb(20, 24, 30)), 1.0);
}

#[test]
fn colours_are_read_strictly() {
    assert_eq!(Rgb::parse("#9DB6CC"), Some(Rgb(0x9D, 0xB6, 0xCC)));
    for bad in ["9DB6CC", "#9DB6C", "#9DB6CCFF", "#GGGGGG", "#9DB6C\u{e9}"] {
        assert_eq!(Rgb::parse(bad), None, "{bad}");
    }
}

#[test]
fn a_low_contrast_text_is_refused() {
    let tokens = shipped_with("color.text.secondary", Value::from("#4A5560"));
    let failed = failures(&tokens);
    assert!(failed.iter().any(|f| f.starts_with("contraste texte secondaire / panneau")), "{failed:?}");
}

#[test]
fn a_length_off_the_grid_is_refused() {
    let failed = failures(&shipped_with("control.entryHeight", Value::from(54)));
    assert!(
        failed.iter().any(|f| f.contains("grille de 4 DIP") && f.contains("control.entryHeight = 54")),
        "{failed:?}"
    );
}

#[test]
fn a_spacing_step_off_the_grid_is_refused() {
    let failed = failures(&shipped_with("space.2", Value::from(7)));
    assert!(failed.iter().any(|f| f.contains("grille de 4 DIP") && f.contains("space.2 = 7")), "{failed:?}");
}

#[test]
fn small_targets_and_wide_gaps_are_refused() {
    assert!(failures(&shipped_with("control.minHit", Value::from(28))).iter().any(|f| f.starts_with("zones")));
    assert!(failures(&shipped_with("control.actionHeight", Value::from(28))).iter().any(|f| f.starts_with("zones")));
    assert!(failures(&shipped_with("control.entryGap", Value::from(8))).iter().any(|f| f.starts_with("4 DIP")));
    assert!(failures(&shipped_with("control.entryIcon", Value::from(24))).iter().any(|f| f.starts_with("icône")));
}

#[test]
fn a_badly_written_colour_is_refused() {
    let failed = failures(&shipped_with("role.floating", Value::from("rgb(26, 31, 38)")));
    assert!(failed.iter().any(|f| f.starts_with("couleurs au format") && f.contains("role.floating")), "{failed:?}");
}

#[test]
fn incomplete_or_foreign_files_are_refused_with_a_reason() {
    assert!(Tokens::parse("{").unwrap_err().starts_with("JSON invalide"));
    assert!(Tokens::parse(r#"{"schemaVersion": 2}"#).unwrap_err().contains("schemaVersion"));
    let mut root: Value = serde_json::from_str(SHIPPED).unwrap();
    root["control"].as_object_mut().unwrap().remove("minHit");
    let error = Tokens::parse(&root.to_string()).unwrap_err();
    assert_eq!(error, "jetons manquants : control.minHit");
}

#[test]
fn the_text_is_kept_as_read() {
    let tokens = Tokens::parse(SHIPPED).unwrap();
    assert_eq!(tokens.text(), SHIPPED.strip_prefix('\u{feff}').unwrap_or(SHIPPED));
    assert_eq!(tokens.get("control.entryHeight"), Some(&Value::from(52)));
}

#[test]
fn a_byte_order_mark_is_accepted() {
    let with_bom = format!("\u{feff}{SHIPPED}");
    let tokens = Tokens::parse(&with_bom).unwrap();
    assert_eq!(tokens.get("control.entryHeight"), Some(&Value::from(52)));
}

#[test]
fn values_of_the_wrong_type_are_refused() {
    let mut root: Value = serde_json::from_str(SHIPPED).unwrap();
    root["radius"]["panel"] = Value::from("16");
    root["motion"]["reduced"] = Value::from(0);
    root["role"]["panel"] = Value::from(32);
    let error = Tokens::parse(&root.to_string()).unwrap_err();
    assert!(error.contains("radius.panel (nombre attendu)"), "{error}");
    assert!(error.contains("motion.reduced (booléen attendu)"), "{error}");
    assert!(error.contains("role.panel (texte attendu)"), "{error}");
}

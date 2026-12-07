use super::*;
use serde_json::json;
use std::fs;

// The filter as the advanced import dialog sends it. Units are the values of
// FILE_SIZE_UNIT in src/types.ts: 1, 1_000, 1_000_000, 1_000_000_000.
// The filename pattern is `.*` so that only the size filter decides: with an
// empty pattern nothing is ever valid (review point 8, first bullet).
fn size_filter(
    value: serde_json::Value,
    unit: serde_json::Value,
    pattern: &str,
) -> AdvancedImportDialogFilter {
    serde_json::from_value(json!({
        "pattern": ".*",
        "size": { "enabled": true, "value": value, "unit": unit, "pattern": pattern }
    }))
    .expect("valid advanced import filter")
}

const GB: u64 = 1_000_000_000;
const MB: u64 = 1_000_000;

fn file_of(dir: &Path, len: usize) -> PathBuf {
    let path = dir.join("img.jpg");
    fs::write(&path, vec![0u8; len]).unwrap();
    path
}

#[test]
fn small_file_is_less_than_one_gigabyte() {
    let dir = tempfile::tempdir().unwrap();
    let file = file_of(dir.path(), 1_000);

    assert!(is_valid_for_advanced_import(
        &file,
        &size_filter(json!(1), json!(GB), "less_than")
    ));
}

// 3 × 1_000_000_000 does not fit in an i32: in debug builds the multiplication
// panics, in release it wraps to a negative limit and "less than 3 GB" matches
// nothing.
#[test]
fn small_file_is_less_than_three_gigabytes() {
    let dir = tempfile::tempdir().unwrap();
    let file = file_of(dir.path(), 1_000);

    assert!(is_valid_for_advanced_import(
        &file,
        &size_filter(json!(3), json!(GB), "less_than")
    ));
}

#[test]
fn small_file_is_not_greater_than_three_gigabytes() {
    let dir = tempfile::tempdir().unwrap();
    let file = file_of(dir.path(), 1_000);

    assert!(!is_valid_for_advanced_import(
        &file,
        &size_filter(json!(3), json!(GB), "greater_than")
    ));
}

// Same overflow reached through megabytes: 5000 MB = 5 GB.
#[test]
fn small_file_is_less_than_five_thousand_megabytes() {
    let dir = tempfile::tempdir().unwrap();
    let file = file_of(dir.path(), 1_000);

    assert!(is_valid_for_advanced_import(
        &file,
        &size_filter(json!(5_000), json!(MB), "less_than")
    ));
}

// A value typed in bytes can be above i32::MAX on its own.
#[test]
fn filter_accepts_a_byte_value_above_two_gigabytes() {
    let result = serde_json::from_value::<AdvancedImportDialogFilter>(json!({
        "pattern": ".*",
        "size": { "enabled": true, "value": 3 * GB, "unit": 1, "pattern": "less_than" }
    }));

    assert!(result.is_ok(), "{:?}", result.err());
}

// Guards the comparisons themselves, so the type change keeps them intact.
#[test]
fn size_filter_compares_against_the_exact_limit() {
    let dir = tempfile::tempdir().unwrap();
    let file = file_of(dir.path(), 2_000);

    let check = |pattern| {
        is_valid_for_advanced_import(&file, &size_filter(json!(2), json!(1_000), pattern))
    };

    assert!(check("equal_to"));
    assert!(!check("less_than"));
    assert!(!check("greater_than"));
}

// The dialog's NumberInput accepts decimals: "1.5 MB" is a sensible filter.
#[test]
fn size_filter_accepts_a_decimal_value() {
    let dir = tempfile::tempdir().unwrap();
    let file = file_of(dir.path(), 1_400_000);

    assert!(is_valid_for_advanced_import(
        &file,
        &size_filter(json!(1.5), json!(MB), "less_than")
    ));
    assert!(!is_valid_for_advanced_import(
        &file,
        &size_filter(json!(1.3), json!(MB), "less_than")
    ));
}

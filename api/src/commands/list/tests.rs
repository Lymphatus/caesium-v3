use super::*;
use serde_json::json;
use std::fs;

// The size filter as the advanced import dialog sends it. Units are the values
// of FILE_SIZE_UNIT in src/types.ts: 1, 1_000, 1_000_000, 1_000_000_000.
fn size_filter(
    value: serde_json::Value,
    unit: serde_json::Value,
    pattern: &str,
) -> AdvancedImportDialogSizeFilter {
    serde_json::from_value(json!({
        "enabled": true, "value": value, "unit": unit, "pattern": pattern
    }))
    .expect("valid size filter")
}

fn no_size_filter() -> AdvancedImportDialogSizeFilter {
    AdvancedImportDialogSizeFilter::default()
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid regex")
}

const GB: u64 = 1_000_000_000;
const MB: u64 = 1_000_000;

fn file_of(dir: &Path, len: usize) -> PathBuf {
    named_file_of(dir, "img.jpg", len)
}

fn named_file_of(dir: &Path, name: &str, len: usize) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, vec![0u8; len]).unwrap();
    path
}

// --- Filename pattern (review point 8, first bullet) ---

// An empty pattern reaches the function as `None`: no name filter. Before the
// fix nothing was ever imported with an empty pattern.
#[test]
fn no_pattern_and_no_size_filter_accepts_any_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = named_file_of(dir.path(), "photo.png", 10);

    assert!(is_valid_for_advanced_import(&file, None, &no_size_filter()));
}

#[test]
fn no_pattern_lets_the_size_filter_decide() {
    let dir = tempfile::tempdir().unwrap();
    let file = file_of(dir.path(), 2_000);

    assert!(is_valid_for_advanced_import(
        &file,
        None,
        &size_filter(json!(3), json!(1_000), "less_than")
    ));
    assert!(!is_valid_for_advanced_import(
        &file,
        None,
        &size_filter(json!(1), json!(1_000), "less_than")
    ));
}

#[test]
fn pattern_filters_by_file_name() {
    let dir = tempfile::tempdir().unwrap();
    let jpg = named_file_of(dir.path(), "photo.jpg", 10);
    let png = named_file_of(dir.path(), "photo.png", 10);
    let re = regex(r".*\.jpg");

    assert!(is_valid_for_advanced_import(
        &jpg,
        Some(&re),
        &no_size_filter()
    ));
    assert!(!is_valid_for_advanced_import(
        &png,
        Some(&re),
        &no_size_filter()
    ));
}

// The pattern is matched against the file name only, not the whole path.
#[test]
fn pattern_ignores_the_parent_folders() {
    let dir = tempfile::tempdir().unwrap();
    let sub = dir.path().join("jpg_folder");
    fs::create_dir(&sub).unwrap();
    let png = named_file_of(&sub, "photo.png", 10);

    assert!(!is_valid_for_advanced_import(
        &png,
        Some(&regex("jpg")),
        &no_size_filter()
    ));
}

// Both filters must pass.
#[test]
fn pattern_and_size_filter_are_combined() {
    let dir = tempfile::tempdir().unwrap();
    let big_jpg = named_file_of(dir.path(), "big.jpg", 5_000);
    let small_jpg = named_file_of(dir.path(), "small.jpg", 500);
    let small_png = named_file_of(dir.path(), "small.png", 500);
    let re = regex(r".*\.jpg");
    let under_1kb = size_filter(json!(1), json!(1_000), "less_than");

    assert!(is_valid_for_advanced_import(
        &small_jpg,
        Some(&re),
        &under_1kb
    ));
    assert!(!is_valid_for_advanced_import(
        &big_jpg,
        Some(&re),
        &under_1kb
    ));
    assert!(!is_valid_for_advanced_import(
        &small_png,
        Some(&re),
        &under_1kb
    ));
}

// With the size filter on, a file whose metadata cannot be read is skipped
// instead of aborting the whole import.
#[test]
fn unreadable_metadata_fails_the_size_filter() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("gone.jpg");

    assert!(!is_valid_for_advanced_import(
        &missing,
        None,
        &size_filter(json!(1), json!(GB), "less_than")
    ));
}

// --- Size filter ---

#[test]
fn small_file_is_less_than_one_gigabyte() {
    let dir = tempfile::tempdir().unwrap();
    let file = file_of(dir.path(), 1_000);

    assert!(is_valid_for_advanced_import(
        &file,
        None,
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
        None,
        &size_filter(json!(3), json!(GB), "less_than")
    ));
}

#[test]
fn small_file_is_not_greater_than_three_gigabytes() {
    let dir = tempfile::tempdir().unwrap();
    let file = file_of(dir.path(), 1_000);

    assert!(!is_valid_for_advanced_import(
        &file,
        None,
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
        None,
        &size_filter(json!(5_000), json!(MB), "less_than")
    ));
}

// A value typed in bytes can be above i32::MAX on its own.
#[test]
fn filter_accepts_a_byte_value_above_two_gigabytes() {
    let result = serde_json::from_value::<AdvancedImportDialogFilter>(json!({
        "pattern": "",
        "size": { "enabled": true, "value": 3 * GB, "unit": 1, "pattern": "less_than" }
    }));

    assert!(result.is_ok(), "{:?}", result.err());
}

// Guards the comparisons themselves.
#[test]
fn size_filter_compares_against_the_exact_limit() {
    let dir = tempfile::tempdir().unwrap();
    let file = file_of(dir.path(), 2_000);

    let check = |pattern| {
        is_valid_for_advanced_import(&file, None, &size_filter(json!(2), json!(1_000), pattern))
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
        None,
        &size_filter(json!(1.5), json!(MB), "less_than")
    ));
    assert!(!is_valid_for_advanced_import(
        &file,
        None,
        &size_filter(json!(1.3), json!(MB), "less_than")
    ));
}

// --- Folders: the filter reaches the files inside (review point 8, second bullet) ---
//
// add_from_advanced_import hands scan_files the same predicate built here.

fn png_at(path: &Path) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    image::RgbImage::new(4, 4)
        .save_with_format(path, image::ImageFormat::Png)
        .unwrap();
    path.to_path_buf()
}

fn scan_with(
    folder: &Path,
    name_regex: Option<&Regex>,
    size: &AdvancedImportDialogSizeFilter,
) -> Vec<PathBuf> {
    let args = vec![FilePath::from(folder.to_path_buf())];
    let (_, mut files) = crate::scan_files::scan_files(&args, None, true, |p: &Path| {
        is_valid_for_advanced_import(p, name_regex, size)
    });
    files.sort();
    files
}

// The folder name does not match `.*\.png`, its files do.
#[test]
fn pattern_is_matched_against_the_files_in_a_folder() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Photos");
    let png = png_at(&folder.join("a.png"));

    let files = scan_with(&folder, Some(&regex(r".*\.png")), &no_size_filter());

    assert_eq!(files, vec![png]);
}

// On Windows a folder's metadata length is 0, so "greater than" used to drop
// the whole folder.
#[test]
fn size_filter_is_checked_on_the_files_in_a_folder() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Photos");
    let png = png_at(&folder.join("a.png"));

    let files = scan_with(
        &folder,
        None,
        &size_filter(json!(1), json!(1), "greater_than"),
    );

    assert_eq!(files, vec![png]);
}

// The folder name matches `photos`, the file inside does not: the folder name
// no longer lets its content through.
#[test]
fn pattern_excludes_files_in_a_matching_folder() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("photos");
    png_at(&folder.join("a.png"));

    let files = scan_with(&folder, Some(&regex("photos")), &no_size_filter());

    assert!(files.is_empty(), "{files:?}");
}

use super::*;
use serde_json::json;
use std::path::PathBuf;

// `has_output_conflicts` answers: would any two images in this list be written
// to the same output file? Only the output options matter here, so every test
// starts from a neutral payload and overrides the output options it cares about.
fn options(output_overrides: serde_json::Value) -> OptionsPayload {
    let mut payload = json!({
        "compression_options": {
            "jpeg": { "quality": 80, "chroma_subsampling": "auto", "progressive": true, "optimize": false, "preserve_icc": true },
            "png": { "quality": 80, "optimization_level": 3, "optimize": false },
            "gif": { "quality": 80 },
            "webp": { "quality": 80, "lossless": false },
            "tiff": { "method": "deflate", "deflate_level": 1 },
            "compression_mode": 0,
            "keep_metadata": true,
            "max_size_value": 500,
            "max_size_unit": 1024
        },
        "resize_options": {
            "resize_enabled": false, "resize_mode": "none", "keep_aspect_ratio": true, "do_not_enlarge": true,
            "width": 0, "height": 0, "width_percentage": 100, "height_percentage": 100, "long_edge": 0, "short_edge": 0
        },
        "output_options": {
            "output_folder": "/out", "same_folder_as_input": false, "keep_folder_structure": false,
            "skip_if_output_is_bigger": true, "move_original_file_enabled": false, "move_original_file_mode": "trash",
            "keep_file_dates_enabled": false, "keep_creation_date": false,
            "keep_last_modified_date": false, "keep_last_access_date": false,
            "output_format": "original", "suffix": ""
        }
    });

    let output_options = payload["output_options"].as_object_mut().expect("object");
    for (key, value) in output_overrides.as_object().expect("object") {
        output_options.insert(key.clone(), value.clone());
    }

    serde_json::from_value(payload).expect("valid options payload")
}

fn image(path: impl Into<PathBuf>) -> CImage {
    let path = path.into().display().to_string();
    CImage {
        id: format!("id-{path}"),
        path,
        ..CImage::default()
    }
}

// An absolute path under the current directory, so that `keep_folder_structure`
// can strip a base folder that really is a prefix on every platform.
fn under_cwd(relative: &str) -> PathBuf {
    std::env::current_dir().expect("cwd").join(relative)
}

#[test]
fn no_conflict_when_every_output_name_is_distinct() {
    let images = [image("/in/a/one.jpg"), image("/in/b/two.jpg")];

    assert_eq!(
        has_output_conflicts(&images, &options(json!({})), ""),
        Some(false)
    );
}

#[test]
fn no_conflict_for_a_single_image() {
    let images = [image("/in/a/img.jpg")];

    assert_eq!(
        has_output_conflicts(&images, &options(json!({})), ""),
        Some(false)
    );
}

// Same basename in two folders, flattened into one output folder.
#[test]
fn conflict_when_two_folders_are_flattened_onto_the_same_name() {
    let images = [image("/in/a/img.jpg"), image("/in/b/img.jpg")];

    assert_eq!(
        has_output_conflicts(&images, &options(json!({})), ""),
        Some(true)
    );
}

// Same folder, two extensions, one target format: both become img.webp.
// This collides whatever the folder options are.
#[test]
fn conflict_when_a_format_conversion_collapses_two_names() {
    let images = [image("/in/a/img.jpg"), image("/in/a/img.png")];
    let options = options(json!({ "same_folder_as_input": true, "output_format": "webp" }));

    assert_eq!(has_output_conflicts(&images, &options, ""), Some(true));
}

// The way out the UI should be suggesting for the flattening case.
#[test]
fn no_conflict_when_keeping_the_folder_structure() {
    let base = under_cwd("in");
    let images = [image(base.join("a/img.jpg")), image(base.join("b/img.jpg"))];
    let options = options(json!({ "keep_folder_structure": true }));

    assert_eq!(
        has_output_conflicts(&images, &options, &base.display().to_string()),
        Some(false)
    );
}

// On NTFS and APFS these two land on the same file, so this must be a conflict.
#[cfg(any(windows, target_os = "macos"))]
#[test]
fn conflict_when_two_output_names_differ_only_by_case() {
    let images = [image("/in/a/IMG.jpg"), image("/in/b/img.jpg")];

    assert_eq!(
        has_output_conflicts(&images, &options(json!({})), ""),
        Some(true)
    );
}

// On a case-sensitive filesystem the same two names are two different files,
// so refusing to compress would be a false positive.
#[cfg(unix)]
#[test]
fn no_conflict_when_output_names_differ_only_by_case_on_a_case_sensitive_fs() {
    let images = [image("/in/a/IMG.jpg"), image("/in/b/img.jpg")];

    assert_eq!(
        has_output_conflicts(&images, &options(json!({})), ""),
        Some(false)
    );
}

// `resolve_output_path` cannot answer when the base folder is not a prefix of
// the input, which happens with a stale base_path or inputs from several roots.
// The check reports None rather than guessing, and the caller refuses the run.
#[test]
fn no_answer_when_the_base_folder_is_not_a_prefix_of_the_input() {
    let images = [image(under_cwd("in/a/img.jpg"))];
    let options = options(json!({ "keep_folder_structure": true }));

    assert_eq!(
        has_output_conflicts(&images, &options, "/not/a/prefix"),
        None
    );
}

// `validate_output_folder` answers: is the output folder something we can
// safely write into? An empty or relative folder would be resolved against the
// process CWD, so files would land wherever the app happened to be started.
// The folder only matters when the output does not go next to the input.
fn is_invalid_output_folder(result: Result<(), CommandError>) -> bool {
    matches!(result, Err(CommandError::InvalidOutputFolder))
}

#[test]
fn output_folder_accepts_an_absolute_path() {
    let folder = under_cwd("out").display().to_string();
    let options = options(json!({ "output_folder": folder }));

    assert!(validate_output_folder(&options).is_ok());
}

// The folder is created later, when the first file is written. Validation
// must neither require it to exist nor create it for a run that may not start.
#[test]
fn output_folder_accepts_a_missing_absolute_path_without_creating_it() {
    let folder = under_cwd("target/does-not-exist-validate-output-folder");
    assert!(!folder.exists(), "fixture folder must not exist");
    let options = options(json!({ "output_folder": folder.display().to_string() }));

    assert!(validate_output_folder(&options).is_ok());
    assert!(!folder.exists(), "validation must not create the folder");
}

// The store default before the user picks a folder.
#[test]
fn output_folder_rejects_an_empty_path() {
    let options = options(json!({ "output_folder": "" }));

    assert!(is_invalid_output_folder(validate_output_folder(&options)));
}

#[test]
fn output_folder_rejects_a_blank_path() {
    let options = options(json!({ "output_folder": "   " }));

    assert!(is_invalid_output_folder(validate_output_folder(&options)));
}

#[test]
fn output_folder_rejects_relative_paths() {
    for folder in ["out", "./out", "../out", "."] {
        let options = options(json!({ "output_folder": folder }));

        assert!(
            is_invalid_output_folder(validate_output_folder(&options)),
            "{folder:?} should be rejected"
        );
    }
}

// On Windows these look rooted but still depend on the current drive or on the
// current directory of a drive, so they are relative for our purposes.
#[cfg(windows)]
#[test]
fn output_folder_rejects_windows_paths_without_a_drive_or_a_root() {
    for folder in [r"\out", r"C:out", "/out"] {
        let options = options(json!({ "output_folder": folder }));

        assert!(
            is_invalid_output_folder(validate_output_folder(&options)),
            "{folder:?} should be rejected"
        );
    }
}

// With "same folder as input" the output folder field is disabled in the UI
// and ignored by `determine_output_directory`, so whatever it holds is fine.
#[test]
fn output_folder_is_ignored_when_writing_next_to_the_input() {
    for folder in ["", "out"] {
        let options = options(json!({ "output_folder": folder, "same_folder_as_input": true }));

        assert!(
            validate_output_folder(&options).is_ok(),
            "{folder:?} should be ignored"
        );
    }
}

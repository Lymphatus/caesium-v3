use super::*;
use std::time::{Duration, SystemTime};

fn options(keep_modified: bool) -> OptionsPayload {
    serde_json::from_value(payload(keep_modified)).expect("valid options payload")
}

fn payload(keep_modified: bool) -> serde_json::Value {
    serde_json::json!({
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
            "output_folder": "", "same_folder_as_input": false, "keep_folder_structure": false,
            "skip_if_output_is_bigger": true, "move_original_file_enabled": false, "move_original_file_mode": "trash",
            "keep_file_dates_enabled": keep_modified, "keep_creation_date": false,
            "keep_last_modified_date": keep_modified, "keep_last_access_date": false,
            "output_format": "original", "suffix": ""
        }
    })
}

fn dir_entries(dir: &Path) -> Vec<OsString> {
    let mut names: Vec<OsString> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    names.sort();
    names
}

#[test]
fn write_output_file_creates_new_file() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.jpg");

    write_output_file(&out, b"compressed", None, &options(false)).unwrap();

    assert_eq!(fs::read(&out).unwrap(), b"compressed");
}

#[test]
fn write_output_file_replaces_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("same.jpg");
    fs::write(&out, b"original content that is longer").unwrap();

    write_output_file(&out, b"new", None, &options(false)).unwrap();

    assert_eq!(fs::read(&out).unwrap(), b"new");
}

#[test]
fn write_output_file_errors_when_parent_dir_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("missing").join("out.jpg");

    let result = write_output_file(&out, b"data", None, &options(false));

    assert!(result.is_err());
    assert!(!out.exists());
}

#[test]
fn write_output_file_leaves_no_temp_files_on_success() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.jpg");

    write_output_file(&out, b"data", None, &options(false)).unwrap();

    assert_eq!(dir_entries(dir.path()), vec![OsString::from("out.jpg")]);
}

#[test]
fn write_output_file_leaves_no_temp_files_when_persist_fails() {
    let dir = tempfile::tempdir().unwrap();
    // A directory as destination makes the final rename fail on every platform.
    let out = dir.path().join("occupied");
    fs::create_dir(&out).unwrap();

    let result = write_output_file(&out, b"data", None, &options(false));

    assert!(result.is_err());
    assert!(out.is_dir());
    assert_eq!(dir_entries(dir.path()), vec![OsString::from("occupied")]);
}

#[test]
fn write_output_file_preserves_modified_time_when_requested() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("input.jpg");
    fs::write(&input, b"input").unwrap();
    let past = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    File::options()
        .write(true)
        .open(&input)
        .unwrap()
        .set_modified(past)
        .unwrap();
    let input_metadata = input.metadata().unwrap();
    let out = dir.path().join("out.jpg");

    write_output_file(&out, b"data", Some(&input_metadata), &options(true)).unwrap();

    assert_eq!(out.metadata().unwrap().modified().unwrap(), past);
}

#[test]
fn write_output_file_does_not_touch_times_when_not_requested() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("input.jpg");
    fs::write(&input, b"input").unwrap();
    let past = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    File::options()
        .write(true)
        .open(&input)
        .unwrap()
        .set_modified(past)
        .unwrap();
    let out = dir.path().join("out.jpg");

    write_output_file(&out, b"data", None, &options(true)).unwrap();

    assert_ne!(out.metadata().unwrap().modified().unwrap(), past);
}

// tempfile creates files with mode 0o600; outputs should stay readable like File::create did.
#[cfg(unix)]
#[test]
fn write_output_file_output_is_readable_by_others() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.jpg");

    write_output_file(&out, b"data", None, &options(false)).unwrap();

    let mode = out.metadata().unwrap().permissions().mode();
    assert_ne!(mode & 0o044, 0, "output mode is {:o}", mode & 0o777);
}

// --- output_overwrites_input -------------------------------------------------
// The guard that decides whether the output path is the input file itself, and
// therefore whether deleting "the original" would delete the only copy.
// The output file normally does not exist yet when this runs.

#[test]
fn overwrites_input_for_the_very_same_path() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("foto.jpg");
    fs::write(&input, b"image").unwrap();

    assert!(output_overwrites_input(&input, &input));
}

#[test]
fn does_not_overwrite_input_for_two_distinct_files() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("foto.jpg");
    let output = dir.path().join("foto_compressed.jpg");
    fs::write(&input, b"image").unwrap();
    fs::write(&output, b"other").unwrap();

    assert!(!output_overwrites_input(&input, &output));
}

#[test]
fn does_not_overwrite_input_when_the_output_does_not_exist_yet() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("foto.jpg");
    fs::write(&input, b"image").unwrap();

    let output = dir.path().join("out.jpg");

    assert!(!output_overwrites_input(&input, &output));
}

// The review's own example: `foto.PNG` compressed to PNG into its own folder
// with no suffix. On NTFS and APFS the output path *is* the input file.
#[test]
fn overwrites_input_on_a_case_mismatch_when_the_filesystem_is_case_insensitive() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("foto.PNG");
    fs::write(&input, b"image").unwrap();
    let output = dir.path().join("foto.png");

    let case_insensitive = output.exists();
    assert_eq!(
        output_overwrites_input(&input, &output),
        case_insensitive,
        "filesystem reports case_insensitive = {case_insensitive}"
    );
}

#[test]
fn overwrites_input_for_a_non_normalized_path_to_the_same_file() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("sub");
    fs::create_dir(&nested).unwrap();
    let input = nested.join("foto.jpg");
    fs::write(&input, b"image").unwrap();
    let output = nested.join("..").join("sub").join("foto.jpg");

    assert!(output_overwrites_input(&input, &output));
}

// Two names, one inode: writing through either one is still a write to the
// user's only copy of those bytes, so the original must not be deleted.
#[test]
fn overwrites_input_for_a_hard_link_to_the_same_file() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("foto.jpg");
    fs::write(&input, b"image").unwrap();
    let output = dir.path().join("linked.jpg");
    if fs::hard_link(&input, &output).is_err() {
        return; // filesystem without hard links
    }

    assert!(output_overwrites_input(&input, &output));
}

#[cfg(unix)]
#[test]
fn overwrites_input_when_the_output_is_a_symlink_to_the_input() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("foto.jpg");
    fs::write(&input, b"image").unwrap();
    let output = dir.path().join("link.jpg");
    std::os::unix::fs::symlink(&input, &output).unwrap();

    assert!(output_overwrites_input(&input, &output));
}

// An input that vanished between import and compression: not the same file as
// the output, and the failure is left to the compression step to report.
#[test]
fn does_not_overwrite_input_when_the_input_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("out.jpg");
    fs::write(&output, b"image").unwrap();

    let input = dir.path().join("gone.jpg");

    assert!(!output_overwrites_input(&input, &output));
}

// --- output_format -----------------------------------------------------------
// The format picked in the Output panel. The frontend sends the values of
// OUTPUT_FORMAT in src/types.ts: original, jpeg, png, tiff, webp.

const QUALITY: u32 = 0;
const SIZE: u32 = 1;

fn format_payload(output_format: &str, compression_mode: u32) -> serde_json::Value {
    let mut payload = payload(false);
    payload["output_options"]["output_format"] = output_format.into();
    payload["compression_options"]["compression_mode"] = compression_mode.into();
    payload
}

fn format_options(output_format: &str, compression_mode: u32) -> OptionsPayload {
    serde_json::from_value(format_payload(output_format, compression_mode))
        .expect("valid options payload")
}

#[test]
fn output_format_accepts_every_value_the_frontend_sends() {
    for format in ["original", "jpeg", "png", "tiff", "webp"] {
        let result = serde_json::from_value::<OptionsPayload>(format_payload(format, QUALITY));
        assert!(result.is_ok(), "{format}: {:?}", result.err());
    }
}

// `jpg` is what the backend matched on before: keep accepting it.
#[test]
fn output_format_accepts_jpg_as_an_alias_of_jpeg() {
    let result = serde_json::from_value::<OptionsPayload>(format_payload("jpg", QUALITY));
    assert!(result.is_ok(), "{:?}", result.err());
}

// An unknown format must be refused when the payload arrives, not turn into
// SupportedFileTypes::Unkn and fail every file one by one.
#[test]
fn output_format_rejects_unknown_values() {
    for format in ["bmp", ""] {
        let result = serde_json::from_value::<OptionsPayload>(format_payload(format, QUALITY));
        assert!(result.is_err(), "{format:?} was accepted");
    }
}

fn output_file_name(input: &str, output_format: &str) -> OsString {
    let mut payload = format_payload(output_format, QUALITY);
    payload["output_options"]["same_folder_as_input"] = true.into();
    let options: OptionsPayload = serde_json::from_value(payload).expect("valid options payload");
    let (_, name) = resolve_output_path(Path::new(input), &options, "").expect("resolvable");
    name
}

#[test]
fn output_file_name_takes_the_extension_of_the_chosen_format() {
    let cases = [
        ("jpeg", "foto.jpg"),
        ("jpg", "foto.jpg"),
        ("png", "foto.png"),
        ("webp", "foto.webp"),
        ("tiff", "foto.tif"),
    ];
    for (format, expected) in cases {
        assert_eq!(
            output_file_name("/in/foto.png", format),
            OsString::from(expected),
            "format {format}"
        );
    }
}

#[test]
fn output_file_name_keeps_the_input_extension_as_is_for_original() {
    assert_eq!(
        output_file_name("/in/foto.JPEG", "original"),
        OsString::from("foto.JPEG")
    );
}

// --- conversion through perform_image_compression ----------------------------
// Real images, encoded in memory by the `image` dev-dependency.

fn write_fixture(dir: &Path, name: &str, format: image::ImageFormat) -> CImage {
    let (width, height) = (64u32, 48u32);
    let pixels = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([(x * 4) as u8, (y * 5) as u8, 128])
    });
    let path = dir.join(name);
    pixels.save_with_format(&path, format).unwrap();
    let mime_type = match format {
        image::ImageFormat::Jpeg => "image/jpeg",
        image::ImageFormat::Png => "image/png",
        other => panic!("no fixture for {other:?}"),
    };
    CImage {
        id: name.to_string(),
        name: name.to_string(),
        path: path.display().to_string(),
        directory: dir.display().to_string(),
        mime_type: mime_type.to_string(),
        size: fs::metadata(&path).unwrap().len(),
        width: width as usize,
        height: height as usize,
        ..CImage::default()
    }
}

fn run_compression(cimage: &CImage, options: &OptionsPayload) -> Option<Vec<u8>> {
    let mut parameters = parse_compression_options(options, cimage);
    perform_image_compression(cimage, options, &mut parameters)
}

fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
}

fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
}

#[test]
fn converts_png_to_jpeg_in_quality_mode() {
    let dir = tempfile::tempdir().unwrap();
    let cimage = write_fixture(dir.path(), "foto.png", image::ImageFormat::Png);

    let output = run_compression(&cimage, &format_options("jpeg", QUALITY));

    let bytes = output.expect("conversion to JPEG failed");
    assert!(is_jpeg(&bytes));
}

#[test]
fn converts_png_to_jpeg_in_size_mode() {
    let dir = tempfile::tempdir().unwrap();
    let cimage = write_fixture(dir.path(), "foto.png", image::ImageFormat::Png);

    let output = run_compression(&cimage, &format_options("jpeg", SIZE));

    let bytes = output.expect("conversion to JPEG failed");
    assert!(is_jpeg(&bytes));
}

// libcaesium refuses to convert to the format the input already has (error
// 10407, "Cannot convert to the same format"). A mixed list converted to JPEG
// contains JPEGs too: those must simply be compressed.
#[test]
fn jpeg_input_with_jpeg_output_is_compressed_in_quality_mode() {
    let dir = tempfile::tempdir().unwrap();
    let cimage = write_fixture(dir.path(), "foto.jpg", image::ImageFormat::Jpeg);

    let output = run_compression(&cimage, &format_options("jpeg", QUALITY));

    let bytes = output.expect("same-format JPEG was not compressed");
    assert!(is_jpeg(&bytes));
}

#[test]
fn jpeg_input_with_jpeg_output_is_compressed_in_size_mode() {
    let dir = tempfile::tempdir().unwrap();
    let cimage = write_fixture(dir.path(), "foto.jpg", image::ImageFormat::Jpeg);

    let output = run_compression(&cimage, &format_options("jpeg", SIZE));

    let bytes = output.expect("same-format JPEG was not compressed");
    assert!(is_jpeg(&bytes));
}

// Same trap, already there before the JPEG fix: it was only hidden for JPEG
// because that conversion always failed.
#[test]
fn png_input_with_png_output_is_compressed_in_quality_mode() {
    let dir = tempfile::tempdir().unwrap();
    let cimage = write_fixture(dir.path(), "foto.png", image::ImageFormat::Png);

    let output = run_compression(&cimage, &format_options("png", QUALITY));

    let bytes = output.expect("same-format PNG was not compressed");
    assert!(is_png(&bytes));
}

// --- JPEG progressive toggle -------------------------------------------------
// libcaesium defaults `jpeg.progressive` to true, so a toggle that is never
// copied into CSParameters silently produces progressive JPEGs for everyone.

fn progressive_options(progressive: bool) -> OptionsPayload {
    let mut payload = payload(false);
    payload["compression_options"]["jpeg"]["progressive"] = progressive.into();
    serde_json::from_value(payload).expect("valid options payload")
}

// The start-of-frame marker says how the scan is encoded: SOF0/SOF1 baseline,
// SOF2 progressive. Walks the segments instead of searching the bytes, so a
// 0xFFC2 inside some other segment cannot fool it.
fn jpeg_frame_marker(bytes: &[u8]) -> Option<u8> {
    let mut i = 2; // past SOI
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            return None;
        }
        let marker = bytes[i + 1];
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            return Some(marker);
        }
        let length = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        i += 2 + length;
    }
    None
}

const SOF0_BASELINE: u8 = 0xC0;
const SOF2_PROGRESSIVE: u8 = 0xC2;

#[test]
fn parse_compression_options_copies_the_progressive_toggle() {
    let cimage = CImage::default();
    for progressive in [true, false] {
        let parameters = parse_compression_options(&progressive_options(progressive), &cimage);
        assert_eq!(parameters.jpeg.progressive, progressive);
    }
}

#[test]
fn jpeg_is_baseline_when_progressive_is_off() {
    let dir = tempfile::tempdir().unwrap();
    let cimage = write_fixture(dir.path(), "foto.jpg", image::ImageFormat::Jpeg);

    let bytes = run_compression(&cimage, &progressive_options(false)).expect("compressed");

    assert_eq!(jpeg_frame_marker(&bytes), Some(SOF0_BASELINE));
}

#[test]
fn jpeg_is_progressive_when_progressive_is_on() {
    let dir = tempfile::tempdir().unwrap();
    let cimage = write_fixture(dir.path(), "foto.jpg", image::ImageFormat::Jpeg);

    let bytes = run_compression(&cimage, &progressive_options(true)).expect("compressed");

    assert_eq!(jpeg_frame_marker(&bytes), Some(SOF2_PROGRESSIVE));
}

// The toggle must survive a conversion too: PNG → JPEG goes through
// convert_in_memory, which builds the JPEG from the same CSParameters.
#[test]
fn png_converted_to_jpeg_is_baseline_when_progressive_is_off() {
    let dir = tempfile::tempdir().unwrap();
    let cimage = write_fixture(dir.path(), "foto.png", image::ImageFormat::Png);
    let mut payload = payload(false);
    payload["compression_options"]["jpeg"]["progressive"] = false.into();
    payload["output_options"]["output_format"] = "jpeg".into();
    let options: OptionsPayload = serde_json::from_value(payload).expect("valid options payload");

    let bytes = run_compression(&cimage, &options).expect("converted");

    assert_eq!(jpeg_frame_marker(&bytes), Some(SOF0_BASELINE));
}

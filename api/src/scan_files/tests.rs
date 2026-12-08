use super::*;
use std::fs;

// Real images, because `is_valid` checks the file header, not the extension.
fn image_at(path: &Path) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let format = match path.extension().and_then(|e| e.to_str()) {
        Some("png") => image::ImageFormat::Png,
        Some("jpg") => image::ImageFormat::Jpeg,
        other => panic!("no fixture for {other:?}"),
    };
    image::RgbImage::new(4, 4)
        .save_with_format(path, format)
        .unwrap();
    path.to_path_buf()
}

fn text_at(path: &Path) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "not an image").unwrap();
    path.to_path_buf()
}

fn args(paths: &[&Path]) -> Vec<FilePath> {
    paths
        .iter()
        .map(|p| FilePath::from(p.to_path_buf()))
        .collect()
}

fn is_jpg(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "jpg")
}

fn sorted(mut files: Vec<PathBuf>) -> Vec<PathBuf> {
    files.sort();
    files
}

// root/
//   a.jpg
//   b.png
//   notes.txt
//   sub/
//     c.jpg
//     d.png
struct Tree {
    _dir: tempfile::TempDir,
    root: PathBuf,
    a_jpg: PathBuf,
    b_png: PathBuf,
    c_jpg: PathBuf,
    d_png: PathBuf,
}

fn tree() -> Tree {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("root");
    let a_jpg = image_at(&root.join("a.jpg"));
    let b_png = image_at(&root.join("b.png"));
    text_at(&root.join("notes.txt"));
    let c_jpg = image_at(&root.join("sub").join("c.jpg"));
    let d_png = image_at(&root.join("sub").join("d.png"));
    Tree {
        _dir: dir,
        root,
        a_jpg,
        b_png,
        c_jpg,
        d_png,
    }
}

// --- No filter: same behaviour as before the predicate existed ---

#[test]
fn accept_all_imports_every_supported_file_recursively() {
    let t = tree();

    let (_, files) = scan_files(&args(&[&t.root]), None, true, |_| true);

    assert_eq!(
        sorted(files),
        sorted(vec![
            t.a_jpg.clone(),
            t.b_png.clone(),
            t.c_jpg.clone(),
            t.d_png.clone()
        ])
    );
}

#[test]
fn accept_all_without_recursion_skips_subfolders() {
    let t = tree();

    let (_, files) = scan_files(&args(&[&t.root]), None, false, |_| true);

    assert_eq!(
        sorted(files),
        sorted(vec![t.a_jpg.clone(), t.b_png.clone()])
    );
}

// --- Filter applied to the files inside a folder (review point 8, second bullet) ---

#[test]
fn filter_applies_to_the_files_inside_a_folder() {
    let t = tree();

    let (_, files) = scan_files(&args(&[&t.root]), None, true, is_jpg);

    assert_eq!(
        sorted(files),
        sorted(vec![t.a_jpg.clone(), t.c_jpg.clone()])
    );
}

#[test]
fn filter_with_no_recursion_only_sees_the_top_level() {
    let t = tree();

    let (_, files) = scan_files(&args(&[&t.root]), None, false, is_jpg);

    assert_eq!(files, vec![t.a_jpg.clone()]);
}

#[test]
fn filter_applies_to_files_passed_directly() {
    let t = tree();

    let (_, files) = scan_files(&args(&[&t.a_jpg, &t.b_png]), None, false, is_jpg);

    assert_eq!(files, vec![t.a_jpg.clone()]);
}

// The predicate only ever sees supported image files, never folders or other
// files: `is_valid` runs first.
#[test]
fn filter_is_only_called_on_supported_files() {
    let t = tree();
    let seen = std::cell::RefCell::new(Vec::new());

    scan_files(&args(&[&t.root]), None, true, |p| {
        seen.borrow_mut().push(p.to_path_buf());
        true
    });

    assert_eq!(
        sorted(seen.into_inner()),
        sorted(vec![
            t.a_jpg.clone(),
            t.b_png.clone(),
            t.c_jpg.clone(),
            t.d_png.clone()
        ])
    );
}

#[test]
fn filter_rejecting_everything_imports_nothing_and_keeps_the_base_path() {
    let t = tree();
    let previous = Some(PathBuf::from("previous"));

    let (base_path, files) = scan_files(&args(&[&t.root]), previous.clone(), true, |_| false);

    assert!(files.is_empty());
    assert_eq!(base_path, previous);
}

// The base path comes from the files that pass the filter, not from the folder
// that was passed in.
#[test]
fn base_path_is_computed_from_the_filtered_files() {
    let t = tree();
    let only_sub = |p: &Path| p.starts_with(t.root.join("sub"));

    let (base_path, files) = scan_files(&args(&[&t.root]), None, true, only_sub);

    assert_eq!(
        sorted(files),
        sorted(vec![t.c_jpg.clone(), t.d_png.clone()])
    );
    assert_eq!(base_path, Some(absolute(t.root.join("sub")).unwrap()));
}

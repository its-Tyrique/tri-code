//! A project's logo: the files its folder already has that look like one, and the one tri-code shows.
//! Found on local folders only for now; an ssh project's folder is read by the Execution service later.

use std::fs;
use std::path::{Component, Path, PathBuf};

/// Where projects keep a logo, most specific first. The first one that exists is the Auto icon.
const CURATED: &[&str] = &[
    "logo.svg",
    "logo.png",
    "icon.svg",
    "icon.png",
    "favicon.svg",
    "favicon.png",
    "favicon.ico",
    "apple-touch-icon.png",
    "public/logo.svg",
    "public/logo.png",
    "public/icon.svg",
    "public/icon.png",
    "public/favicon.svg",
    "public/favicon.png",
    "public/favicon.ico",
    "public/apple-touch-icon.png",
    "static/logo.svg",
    "static/logo.png",
    "static/icon.svg",
    "static/icon.png",
    "static/favicon.ico",
    "assets/logo.svg",
    "assets/logo.png",
    "assets/icon.svg",
    "assets/icon.png",
    "src/assets/logo.svg",
    "src/assets/logo.png",
    "src/assets/icon.svg",
    "src/assets/icon.png",
    "app/icon.svg",
    "app/icon.png",
    "src/app/icon.svg",
    "src/app/icon.png",
    "src-tauri/icons/icon.png",
    "src-tauri/icons/128x128.png",
    "resources/icon.png",
    "build/icon.png",
    ".github/logo.svg",
    ".github/logo.png",
    "docs/logo.svg",
    "docs/logo.png",
];

/// A file whose name holds one of these, with a logo extension, is a logo wherever it sits.
const KEYS: &[&str] = &["favicon", "logo", "brand", "wordmark", "mark", "icon"];
/// Extensions a logo can have. SVG first: it stays sharp at any size.
const EXTENSIONS: &[&str] = &["svg", "png", "ico", "webp", "jpg", "jpeg"];
/// Directories never worth walking into.
const NOISE: &[&str] = &[
    "node_modules",
    ".git",
    "dist",
    "build",
    "out",
    "target",
    "coverage",
    ".next",
    ".nuxt",
    ".svelte-kit",
    "vendor",
    ".venv",
    "venv",
    "__pycache__",
    ".cache",
    ".turbo",
    ".parcel-cache",
];
/// How deep the generic walk goes below the project root, and how many logos are offered.
const MAX_DEPTH: usize = 4;
const MAX_CANDIDATES: usize = 60;
/// Bigger files are skipped: a logo is drawn at 28px.
const MAX_BYTES: u64 = 256 * 1024;

/// The Auto icon: the first curated logo the folder has.
pub fn auto(root: &Path) -> Option<String> {
    CURATED
        .iter()
        .find(|file| is_file(&root.join(file)))
        .map(|file| (*file).to_owned())
}

/// Every logo the folder offers, the likely ones first.
pub fn candidates(root: &Path) -> Vec<String> {
    let mut found: Vec<String> = CURATED
        .iter()
        .filter(|file| is_file(&root.join(file)))
        .map(|f| (*f).to_owned())
        .collect();
    walk(root, root, 0, &mut found);
    found.sort_by_key(|file| rank(file));
    found.dedup();
    found.truncate(MAX_CANDIDATES);
    found
}

/// Whether `file`, relative to the project's folder, is a logo the folder really has: a logo-looking name,
/// a small regular file inside the folder, and no way out of it.
pub fn is_logo(root: &Path, file: &str) -> bool {
    let relative = Path::new(file);
    if relative.components().any(|part| !matches!(part, Component::Normal(_))) || !looks_like_logo(file) {
        return false;
    }
    let Ok(resolved) = fs::canonicalize(root.join(relative)) else {
        return false;
    };
    resolved.starts_with(root) && is_file(&resolved)
}

/// The absolute path of a logo the folder has, for serving.
pub fn resolve(root: &Path, file: &str) -> Option<PathBuf> {
    is_logo(root, file).then(|| root.join(file))
}

fn walk(root: &Path, dir: &Path, depth: usize, found: &mut Vec<String>) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !NOISE.contains(&name.as_str()) {
                walk(root, &path, depth + 1, found);
            }
        } else if looks_like_logo(&name)
            && is_file(&path)
            && let Ok(relative) = path.strip_prefix(root)
        {
            found.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// A logo-looking name: a logo extension, and a stem with one of the KEYS (or a curated path).
fn looks_like_logo(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    let stem = stem.to_ascii_lowercase();
    EXTENSIONS.iter().any(|known| known.eq_ignore_ascii_case(extension)) && KEYS.iter().any(|key| stem.contains(key))
}

/// Curated paths first in their order, then the rest by key word, extension and depth.
fn rank(file: &str) -> (usize, usize, usize, usize, String) {
    if let Some(index) = CURATED.iter().position(|curated| *curated == file) {
        return (0, index, 0, 0, file.to_owned());
    }
    let name = file.rsplit('/').next().unwrap_or(file);
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    let stem = stem.to_ascii_lowercase();
    let key = KEYS.iter().position(|key| stem.contains(key)).unwrap_or(KEYS.len());
    let extension = EXTENSIONS
        .iter()
        .position(|known| known.eq_ignore_ascii_case(extension))
        .unwrap_or(EXTENSIONS.len());
    (1, key, extension, file.matches('/').count(), file.to_owned())
}

fn is_file(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() <= MAX_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_logo_name_needs_a_logo_extension_and_a_key_word() {
        assert!(looks_like_logo("assets/brand-mark.svg"));
        assert!(looks_like_logo("Logo.PNG"));
        assert!(!looks_like_logo("logo.txt"));
        assert!(!looks_like_logo("notes.png"));
    }

    #[test]
    fn curated_paths_rank_before_generic_ones() {
        assert!(rank("logo.png") < rank("public/logo.svg"));
        assert!(rank("public/logo.svg") < rank("brand/logo.svg"));
    }

    #[test]
    fn a_path_out_of_the_folder_is_not_a_logo() {
        let root = std::env::temp_dir().join(format!("tri-logo-unit-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        assert!(!is_logo(&root, "../logo.png"));
        assert!(!is_logo(&root, "/etc/logo.png"));
        fs::remove_dir_all(&root).ok();
    }
}

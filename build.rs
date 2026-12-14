use std::path::Path;

fn main() {
  // Only re-run Tailwind + icon staging when sources or styles actually change
  // (avoids dirtying the crate on edits to README, public/, assets/, workflows, etc.).
  println!("cargo::rerun-if-changed=build.rs");
  println!("cargo::rerun-if-changed=styles.css");
  watch_dir(Path::new("src"));

  // Scan `src/` for Tailwind classes and compile `styles.css` (theme + utilities).
  topcoat::tailwind::BuildConfig::new()
    .input("styles.css")
    .render()
    .unwrap();

  // Stage the Lucide icon set for `iconify_icon!("lucide:...")`.
  topcoat::icon::iconify::BuildConfig::new()
    .icon_set("lucide")
    .stage()
    .unwrap();
}

fn watch_dir(dir: &Path) {
  println!("cargo::rerun-if-changed={}", dir.display());
  let Ok(entries) = std::fs::read_dir(dir) else {
    return;
  };
  for entry in entries.flatten() {
    let path = entry.path();
    if path.is_dir() {
      watch_dir(&path);
    } else if path.extension().is_some_and(|ext| ext == "rs") {
      println!("cargo::rerun-if-changed={}", path.display());
    }
  }
}

// Probe 5g-10 (a): what Rust's std (the Win32 API as gEdit uses it) does with a name.
// One case per process, so a name that blocks can be killed from outside.
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = env::args().collect();
    let dir = PathBuf::from(&args[1]);
    let name = &args[2];
    let kind = args[3].as_str();
    env::set_current_dir(&dir).unwrap();
    let path: PathBuf = if kind == "absolute" { dir.join(name) } else { PathBuf::from(name) };
    let full = std::path::absolute(&path).map(|p| p.display().to_string());
    let written = fs::File::create(&path)
        .and_then(|mut f| f.write_all(b"hi"))
        .map(|()| "ok")
        .map_err(|e| format!("error {:?}: {e}", e.raw_os_error()));
    // The verbatim spelling lists what is really in the folder.
    let verbatim = format!(r"\\?\{}", dir.display());
    let listed: Vec<String> = fs::read_dir(Path::new(&verbatim))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    let meta = fs::metadata(&path)
        .map(|m| format!("is_file={} len={}", m.is_file(), m.len()))
        .map_err(|e| format!("error {:?}", e.raw_os_error()));
    let canonical = fs::canonicalize(&path)
        .map(|p| p.display().to_string())
        .map_err(|e| format!("error {:?}", e.raw_os_error()));
    println!(
        "RUST {kind:8} {name:12} absolute()={full:?} create+write={written:?} folder_now={listed:?} metadata={meta:?} canonicalize={canonical:?}"
    );
    for entry in &listed {
        let _ = fs::remove_file(Path::new(&verbatim).join(entry));
    }
}

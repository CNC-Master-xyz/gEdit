// Probe 5g-10 (b): what gEdit's fallback `Command::new("python")` gets, and what std says
// about the alias file itself (python.rs asks `metadata().is_file()`).
use std::process::Command;

fn main() {
    let alias = std::env::args().nth(1).unwrap();
    match std::fs::metadata(&alias) {
        Ok(m) => println!("RUST alias metadata: is_file={} len={}", m.is_file(), m.len()),
        Err(e) => println!("RUST alias metadata: error {:?}: {e}", e.raw_os_error()),
    }
    for args in [&["--version"][..], &["-c", "print(1)"][..]] {
        match Command::new("python").args(args).output() {
            Ok(o) => println!(
                "RUST python {args:?}: code={:?} stdout={:?} stderr={:?}",
                o.status.code(),
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            ),
            Err(e) => println!("RUST python {args:?}: could not start: {:?}: {e}", e.raw_os_error()),
        }
    }
}

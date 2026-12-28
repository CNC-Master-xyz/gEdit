// rust-tests.sh: the Rust unit tests of harness.rs, as a module of the patched app that sync.sh
// builds. Run it after sync.sh.
// Usage: rust-tests.sh
//
// harness.rs is not part of `src-tauri`, so the `cargo test` of the `rust` job in ci.yml never
// sees it. Its tests hold the scratch-path guard, which decides what a scenario may remove.
// Exit code 0: every `#[test]` of harness.rs ran and passed, 1: one failed, or fewer ran than
// the file declares (a filter that matches nothing is not a pass), 2: nothing to test yet.

import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import { rhDir, syncedApp } from './core.mjs'

const rh = rhDir()
const synced = syncedApp(rh, 'rust-tests')
const declared = synced.harnessRs.match(/^\s*#\[test\]/gm)?.length ?? 0

// The features sync.sh builds with, and its target folder, so the dependencies it compiled are reused.
const run = spawnSync('cargo', ['test', '--lib', '--features', 'tauri/custom-protocol', 'harness::'], {
  cwd: synced.tauriDir,
  stdio: ['inherit', 'pipe', 'inherit'],
  encoding: 'utf8',
  maxBuffer: 1 << 26,
  env: { ...process.env, CARGO_TARGET_DIR: path.join(rh, 'target') },
})
if (run.error) {
  console.error(`rust-tests: cargo could not be started: ${run.error.message}`)
  process.exit(2)
}
fs.writeSync(1, run.stdout)
if (run.status !== 0) process.exit(1)
const passed = Number(run.stdout.match(/test result: ok\. (\d+) passed/)?.[1] ?? 0)
if (!declared || passed !== declared) {
  console.error(`rust-tests: harness.rs declares ${declared} tests, ${passed} ran and passed`)
  process.exit(1)
}

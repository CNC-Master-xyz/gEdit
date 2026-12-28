// The CI checks stay wired in (T184, T199-T203). A check that nobody calls proves nothing, and
// a workflow cannot be run here, so this is what a unit test can say about it: the steps are
// there, the scripts and commands they name exist, and the old step they replace is gone.
// What the steps *do* is pinned by the tests of the scripts themselves (checkBundle,
// controlBytes, licenseList, checkAnonymized, checkChangelog) and by running the same commands locally.

import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));
const read = (rel: string) => readFileSync(ROOT + rel, 'utf8').replace(/\r\n/g, '\n');
const CI = read('.github/workflows/ci.yml');
const HARNESS = read('.github/workflows/harness.yml');

/** One job of a workflow: from its `  name:` line to the next job. */
function job(workflow: string, name: string): string {
  const start = workflow.indexOf(`\n  ${name}:\n`);
  if (start < 0) throw new Error(`no job ${name}`);
  const next = workflow.slice(start + 1).search(/\n {2}[a-z][\w-]*:\n/);
  return next < 0 ? workflow.slice(start) : workflow.slice(start, start + 1 + next);
}

describe('ci.yml: the checks job', () => {
  const checks = job(CI, 'checks');

  it.each([
    ['the bundle scan, on the build', 'node scripts/check-bundle.mjs build'],
    ['the exact licence list', 'node scripts/check-license-list.mjs'],
    ['the NUL and control byte scan', 'node scripts/check-control-bytes.mjs'],
    ['the type check of the harness scripts', 'npx tsc -p tests/runtime/harness'],
    ['the changelog check', 'npm run changelog:check'],
  ])('runs %s', (_what, command) => {
    expect(checks).toContain(`run: ${command}`);
  });

  it('runs the bundle scan after the build, not before', () => {
    expect(checks.indexOf('npm run build')).toBeGreaterThan(0);
    expect(checks.indexOf('check-bundle.mjs')).toBeGreaterThan(checks.indexOf('npm run build'));
  });

  it('checks out the whole history, which the changelog check reads', () => {
    // The first step is the checkout; it has to ask for every commit and the tags (v1.2.0).
    expect(checks).toMatch(/- uses: actions\/checkout@v\d+\n\s+with:\n(?:\s+#[^\n]*\n)*\s+fetch-depth: 0\n/);
  });

  it('wires changelog:check to the script, which has the default range', () => {
    const scripts = JSON.parse(read('package.json')).scripts as Record<string, string>;
    expect(scripts['changelog:check']).toBe('node scripts/check-changelog.mjs');
    expect(existsSync(ROOT + 'scripts/check-changelog.mjs')).toBe(true);
    expect(read('scripts/check-changelog.mjs')).toContain('BASE_TAG = "v1.2.0"');
  });

  it('no longer greps the bundle for eval and Function', () => {
    expect(checks).not.toMatch(/grep -rn?E?q? .*(Function|eval)/);
    expect(checks).not.toContain("grep -rq '__gedit'");
  });
});

describe('ci.yml: a pull request of documentation only needs no macOS runner', () => {
  it('asks the script on the merge commit of the pull request and its parents', () => {
    const changes = job(CI, 'changes');
    expect(changes).toContain('run: node scripts/ci-docs-only.mjs');
    expect(changes).toContain('fetch-depth: 2\n');
    expect(changes).toContain('code: ${{ steps.paths.outputs.code }}');
  });

  it('leaves out the Rust and bundle jobs only when the script said so', () => {
    // `!= 'false'`, never `== 'true'`: a job that failed says nothing, and then everything runs.
    expect(job(CI, 'rust')).toContain("if: ${{ !cancelled() && needs.changes.outputs.code != 'false' }}");
    expect(job(CI, 'bundle')).toContain("needs.changes.outputs.code != 'false'");
    expect(job(CI, 'bundle')).toContain("needs.checks.result == 'success'");
  });

  it('never leaves out the checks, which hold the docs link and changelog checks', () => {
    expect(job(CI, 'checks')).not.toContain('needs.changes');
  });
});

describe('ci.yml: which systems the Rust and bundle jobs run on', () => {
  /** The matrix expression of the job `rust`, evaluated as GitHub does for strings with && and ||. */
  function rustSystems(event: string, ref: string, inputs: { macos?: string } = {}): string[] {
    const expression = /os: \$\{\{ (fromJSON\(.*\)) \}\}\n/.exec(job(CI, 'rust'))?.[1];
    if (!expression) throw new Error('the job rust has no matrix expression');
    type Run = (github: object, inputs: object, fromJSON: (text: string) => string[], format: (pattern: string, value: string) => string) => string[];
    const run = new Function('github', 'inputs', 'fromJSON', 'format', `return ${expression.replaceAll('==', '===')};`) as Run;
    return run(
      { event_name: event, ref },
      inputs,
      (text) => JSON.parse(text) as string[],
      (pattern, value) => pattern.replace('{0}', value),
    );
  }

  it('runs Rust on Windows and Linux only on a pull request, which takes no macOS runner', () => {
    expect(rustSystems('pull_request', 'refs/pull/1/merge')).toEqual(['windows-latest', 'ubuntu-22.04']);
    expect(job(CI, 'bundle')).toContain('os: [windows-latest, ubuntu-22.04]\n');
  });

  it.each([
    ['a push to dev', 'push', 'refs/heads/dev'],
    ['a push to main', 'push', 'refs/heads/main'],
    ['a run by hand', 'workflow_dispatch', 'refs/heads/dev'],
    ['a release tag', 'push', 'refs/tags/v1.3.0'],
  ])('runs Rust on all three on %s', (_what, event, ref) => {
    expect(rustSystems(event, ref)).toEqual(['macos-15', 'windows-latest', 'ubuntu-22.04']);
  });

  it('takes the Intel image only when a run by hand asks for it', () => {
    expect(CI).toContain('options: [macos-15, macos-15-intel]\n        default: macos-15\n');
    expect(rustSystems('workflow_dispatch', 'refs/heads/dev', { macos: 'macos-15-intel' })).toEqual(['macos-15-intel', 'windows-latest', 'ubuntu-22.04']);
    expect(rustSystems('workflow_dispatch', 'refs/heads/dev', { macos: 'macos-15' })).toEqual(['macos-15', 'windows-latest', 'ubuntu-22.04']);
  });

  it('keeps a run by hand out of the group of the push runs, which it would cancel', () => {
    expect(CI).toContain("group: ci-${{ github.workflow }}-${{ github.ref }}${{ github.event_name == 'workflow_dispatch' && '-manual' || '' }}\n");
  });

  it('asks for a macOS runner in the job rust only', () => {
    for (const name of ['changes', 'checks', 'python', 'bundle']) expect(job(CI, name), name).not.toMatch(/^(?!\s*#).*macos/m);
  });

  it('builds the macOS bundle in the macOS leg, also when a test step failed, and not when a release asks to leave it out', () => {
    const rust = job(CI, 'rust');
    expect(rust).toContain("if: ${{ !cancelled() && runner.os == 'macOS' && steps.packages.outcome == 'success' && !inputs.skip-bundles }}\n        run: npx tauri build --debug\n");
    expect(rust).toContain('- id: packages\n        run: npm ci\n');
    expect(rust).toContain("if: ${{ !cancelled() && steps.debug-bundle.outcome == 'success' }}");
    expect(rust).toContain('src-tauri/target/debug/bundle/dmg/*.dmg');
    // after every test, so that a failed bundle keeps no test from running
    expect(rust.indexOf('npx tauri build --debug')).toBeGreaterThan(rust.lastIndexOf('cargo test'));
    expect(rust).toContain("timeout-minutes: ${{ startsWith(matrix.os, 'macos') && 105 || 45 }}\n");
  });

  it('builds no bundle in the job bundle on a push to dev, which builds the macOS one only', () => {
    expect(job(CI, 'bundle')).toContain("&& !(github.event_name == 'push' && github.ref == 'refs/heads/dev') && !inputs.skip-bundles");
  });
});

describe('ci.yml: the python job', () => {
  const python = job(CI, 'python');

  it('runs the demo scripts on Linux with Python 3.12 and 3.9, and on Windows', () => {
    expect(python).toContain("- { os: ubuntu-22.04, python: '3.12' }");
    expect(python).toContain("- { os: ubuntu-22.04, python: '3.9' }");
    expect(python).toContain("- { os: windows-latest, python: '3.12' }");
    expect(python).toContain('runs-on: ${{ matrix.os }}');
    expect(python).toMatch(/- name: Demo scripts\n\s+run: python -m unittest tests\.python\.test_demo_scripts\n/);
    // The module exists, so no leg can silently run nothing.
    expect(existsSync(ROOT + 'tests/python/test_demo_scripts.py')).toBe(true);
  });

  it('no longer runs the Python oracle or its comparisons (AD-60)', () => {
    expect(existsSync(ROOT + 'tests/python/oracle')).toBe(false);
    expect(CI).not.toContain('full: true');
    expect(CI).not.toContain('discover -s tests/python');
    expect(CI).not.toContain('rust_scripts_compare');
    expect(CI).not.toContain('test_builtin_headers');
    // The demo scripts are the only Python tests left.
    expect(readdirSync(ROOT + 'tests/python').filter((name) => name.startsWith('test_'))).toEqual(['test_demo_scripts.py']);
  });

  it('gives every leg a short time limit', () => {
    expect(python).toContain('timeout-minutes: 10\n');
  });

  it('turns line-ending conversion off for the Windows checkout, before the checkout', () => {
    expect(python.indexOf('core.autocrlf false')).toBeGreaterThan(0);
    expect(python.indexOf('core.autocrlf false')).toBeLessThan(python.indexOf('actions/checkout'));
    expect(python).toContain("if: runner.os == 'Windows'");
  });

  it('keeps the names of the jobs, which may be required checks', () => {
    expect(python).toContain("name: Python ${{ matrix.python }}${{ matrix.os == 'windows-latest' && ' (Windows)' || '' }}");
  });
});

describe('harness.yml', () => {
  it('lints harness.rs after the build and before the suite', () => {
    const sync = HARNESS.indexOf('tests/runtime/sync.sh');
    const clippy = HARNESS.indexOf('tests/runtime/clippy.sh');
    const suite = HARNESS.indexOf('tests/runtime/suite.sh');
    expect(sync).toBeGreaterThan(0);
    expect(clippy).toBeGreaterThan(sync);
    expect(suite).toBeGreaterThan(clippy);
  });

  it('runs the Rust tests of harness.rs after the build and before the suite, which relies on their guard', () => {
    const tests = HARNESS.indexOf('tests/runtime/rust-tests.sh');
    expect(tests).toBeGreaterThan(HARNESS.indexOf('tests/runtime/sync.sh'));
    expect(HARNESS.indexOf('tests/runtime/suite.sh')).toBeGreaterThan(tests);
  });
});

describe('what the workflows run exists', () => {
  const commands = [...(CI + HARNESS).matchAll(/\bnode ((?:scripts|tests)\/[\w./-]+)/g)].map((m) => m[1]);
  const shells = [...(CI + HARNESS).matchAll(/\b(tests\/runtime\/[\w-]+\.sh)\b/g)].map((m) => m[1]);

  it('names at least the new scripts', () => {
    expect(commands).toEqual(expect.arrayContaining(['scripts/check-bundle.mjs', 'scripts/check-license-list.mjs', 'scripts/check-control-bytes.mjs']));
    expect(shells).toEqual(expect.arrayContaining(['tests/runtime/clippy.sh', 'tests/runtime/rust-tests.sh', 'tests/runtime/sync.sh']));
  });

  it.each([...new Set([...commands, ...shells])])('%s is a file', (path) => {
    expect(existsSync(ROOT + path), path).toBe(true);
  });

  it('has the harness type-check configuration', () => {
    expect(existsSync(ROOT + 'tests/runtime/harness/tsconfig.json')).toBe(true);
  });
});

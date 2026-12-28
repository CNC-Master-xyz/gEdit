// Tests for scripts/ci-docs-only.mjs, which decides whether ci.yml may leave out the jobs that
// build the app. Every doubt has to read as "code".

import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it } from 'vitest';
import { isDocsOnly } from '../../scripts/ci-docs-only.mjs';

const SCRIPT = fileURLToPath(new URL('../../scripts/ci-docs-only.mjs', import.meta.url));

describe('isDocsOnly', () => {
  it('takes docs/** and the Markdown files in the root', () => {
    expect(isDocsOnly(['docs/planning/roadmap.md', 'docs/user/img/a.png', 'CHANGELOG.md', 'README.md'])).toBe(true);
  });

  it.each([
    ['a source file', 'src/lib/core/x.ts'],
    ['a Markdown file below another folder', 'tests/runtime/README.md'],
    ['a fixture with a Markdown name', 'tests/fixtures/p4c/README.md'],
    ['a demo script file the app embeds', 'src-tauri/demo-scripts/README.md'],
    ['a workflow', '.github/workflows/ci.yml'],
    ['a folder that only starts like docs', 'docs-old/a.md'],
    ['another file in the root', 'package.json'],
    ['a quoted name', '"docs/a.md"'],
  ])('is not fooled by %s', (_what, path) => {
    expect(isDocsOnly(['docs/a.md', path])).toBe(false);
  });

  it('calls an empty change code', () => {
    expect(isDocsOnly([])).toBe(false);
  });
});

describe('the script on a merge commit', () => {
  const dirs: string[] = [];
  afterEach(() => {
    for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
  });

  /** A repository whose HEAD is the merge of a branch that `change` edited; returns what the script writes. */
  function run(change: (dir: string, git: (...args: string[]) => void) => void, event = 'pull_request', merge = true): string {
    const dir = mkdtempSync(join(tmpdir(), 'gedit-docs-only-'));
    dirs.push(dir);
    const repo = join(dir, 'repo');
    mkdirSync(repo);
    const git = (...args: string[]) => {
      execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t.test', '-c', 'commit.gpgsign=false', ...args], { cwd: repo, stdio: 'pipe' });
    };
    const write = (path: string, text: string) => {
      mkdirSync(dirname(join(repo, path)), { recursive: true });
      writeFileSync(join(repo, path), text);
    };
    git('init', '-q', '-b', 'main');
    write('src/a.ts', 'export const a = 1;\n'.repeat(20));
    write('docs/a.md', 'a\n');
    git('add', '-A');
    git('commit', '-q', '-m', 'one');
    git('switch', '-q', '-c', 'work');
    change(repo, git);
    git('add', '-A');
    git('commit', '-q', '-m', 'two');
    if (merge) {
      git('switch', '-q', 'main');
      git('merge', '-q', '--no-ff', '-m', 'merge', 'work');
    }
    const output = join(dir, 'output');
    writeFileSync(output, '');
    const result = spawnSync(process.execPath, [SCRIPT], { cwd: repo, encoding: 'utf8', env: { ...process.env, GITHUB_EVENT_NAME: event, GITHUB_OUTPUT: output } });
    expect(result.status, result.stderr).toBe(0);
    return readFileSync(output, 'utf8');
  }

  const docs = (repo: string) => writeFileSync(join(repo, 'docs/a.md'), 'b\n');

  it('says code=false for a change of the documentation', () => {
    expect(run(docs)).toBe('code=false\n');
  });

  it('says code=true for a change of the code', () => {
    expect(run((repo) => writeFileSync(join(repo, 'src/a.ts'), 'export const a = 2;\n'))).toBe('code=true\n');
  });

  it('says code=true for a file moved from the code into docs/', () => {
    expect(run((_repo, git) => git('mv', 'src/a.ts', 'docs/a.ts'))).toBe('code=true\n');
  });

  it('says code=true on another event than a pull request', () => {
    expect(run(docs, 'push')).toBe('code=true\n');
  });

  it('says code=true when HEAD is not a merge commit', () => {
    expect(run(docs, 'pull_request', false)).toBe('code=true\n');
  });
});

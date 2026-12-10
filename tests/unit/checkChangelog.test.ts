// Tests for scripts/check-changelog.mjs, the CI check that a `feat` or a `fix` commit changes
// CHANGELOG.md in the same commit. The decision is a pure function (checkCommits), tested
// with made-up commits; one test runs the script itself on a throwaway Git repository.

import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it } from 'vitest';
import {
  BASE_TAG,
  checkCommits,
  hasChangelogNone,
  needsChangelogEntry,
  parseSubject,
} from '../../scripts/check-changelog.mjs';

const SCRIPT = fileURLToPath(new URL('../../scripts/check-changelog.mjs', import.meta.url));

const commit = (subject: string, files: string[] = [], body = '') => ({ sha: 'abcdef0123456789', subject, body, files });
const failed = (subject: string, files: string[] = [], body = '') => checkCommits([commit(subject, files, body)]);

describe('parseSubject', () => {
  it.each([
    ['feat: add a thing', 'feat', null, false],
    ['fix(backplot): draw the arc', 'fix', 'backplot', false],
    ['feat!: drop a setting', 'feat', null, true],
    ['fix(core)!: change a rule', 'fix', 'core', true],
    ['FEAT: upper case', 'feat', null, false],
    ['refactor(core): split the module', 'refactor', 'core', false],
    ['chore: bump', 'chore', null, false],
  ])('reads %s', (subject, type, scope, breaking) => {
    expect(parseSubject(subject)).toMatchObject({ type, scope, breaking });
  });

  it.each([
    'Rotate and Mirror at an angle: linear again on large arc programs',
    'Cleanup before v1.2.0: Built-in Commands, a quick start',
    'Merge pull request #5 from x/y',
    'Fix the thing',
    'fix:no space',
    'fix: ',
    'feat(): empty scope',
    'feat (scope): space before the scope',
    'Revert "feat: x"',
    '',
  ])('does not read %j as a Conventional Commit', (subject) => {
    expect(parseSubject(subject)).toBeNull();
  });
});

describe('hasChangelogNone', () => {
  it.each(['Changelog: none', 'changelog: NONE', 'text\n\nChangelog:none\nCo-Authored-By: x', '  Changelog: none  '])(
    'sees it in %j',
    (body) => expect(hasChangelogNone(body)).toBe(true),
  );
  it.each(['', 'Changelog: none of your business', 'See Changelog: none', 'Changelog: some'])('does not see it in %j', (body) =>
    expect(hasChangelogNone(body)).toBe(false),
  );
});

describe('checkCommits: feat and fix need a CHANGELOG.md change', () => {
  it.each(['feat: add a thing', 'fix: repair a thing', 'feat(scope): x', 'fix(scope): x', 'feat!: x', 'fix(scope)!: x'])(
    '%s without a changelog change fails',
    (subject) => {
      const result = failed(subject, ['src/a.ts']);
      expect(result).toHaveLength(1);
      expect(result[0].subject).toBe(subject);
      expect(result[0].sha).toBe('abcdef0123456789');
    },
  );

  it('fails when the commit changes no file at all', () => {
    expect(failed('fix: x', [])).toHaveLength(1);
    expect(checkCommits([{ sha: 'a', subject: 'fix: x' }])).toHaveLength(1);
  });

  it.each(['feat: add a thing', 'fix(scope): repair', 'feat!: drop'])('%s with a changelog change passes', (subject) => {
    expect(failed(subject, ['src/a.ts', 'CHANGELOG.md'])).toEqual([]);
  });

  it('wants CHANGELOG.md itself, not a file of the same name elsewhere', () => {
    expect(failed('fix: x', ['docs/CHANGELOG.md', 'CHANGELOG.md.bak'])).toHaveLength(1);
  });

  it('lets a commit say that no user can notice it', () => {
    expect(failed('fix(tests): a test that fails at midnight', ['tests/unit/a.test.ts'], 'Changelog: none')).toEqual([]);
    expect(failed('fix: x', ['a.ts'], 'Why.\n\nchangelog: NONE\n\nCo-Authored-By: x')).toEqual([]);
  });

  it('names the commit and says what to do', () => {
    const [failure] = failed('feat(backplot): show the caliper', ['src/a.ts']);
    expect(failure.reason).toContain('CHANGELOG.md');
    expect(failure.reason).toContain('Unreleased');
    expect(failure.reason).toContain('Changelog: none');
  });

  it('reports every failing commit, and only those', () => {
    const result = checkCommits([
      { sha: '1', subject: 'feat: a', files: ['CHANGELOG.md'] },
      { sha: '2', subject: 'fix: b', files: ['a.ts'] },
      { sha: '3', subject: 'refactor: c', files: ['a.ts'] },
      { sha: '4', subject: 'feat: d', files: ['b.ts'] },
    ]);
    expect(result.map((r) => r.sha)).toEqual(['2', '4']);
  });
});

describe('checkCommits: what needs no entry', () => {
  it.each(['refactor', 'perf', 'test', 'docs', 'build', 'ci', 'chore', 'style', 'revert'])('%s passes', (type) => {
    expect(failed(`${type}: something`, ['src/a.ts'])).toEqual([]);
    expect(failed(`${type}(scope)!: something`, ['src/a.ts'])).toEqual([]);
  });

  it.each([
    'Rotate and Mirror at an angle: linear again on large arc programs',
    'Fix the cursor jump when you save',
    'Add the thing',
    'Merge branch dev into main',
    'Revert "feat: x"',
  ])('free prose passes: %s', (subject) => {
    expect(failed(subject, ['src/a.ts'])).toEqual([]);
  });

  it('never looks at a merge commit', () => {
    expect(needsChangelogEntry({ sha: 'a', subject: 'feat: merged', merge: true })).toBe(false);
    expect(checkCommits([{ sha: 'a', subject: 'feat: merged', merge: true, files: [] }])).toEqual([]);
  });

  it('passes an empty range', () => {
    expect(checkCommits([])).toEqual([]);
  });
});

describe('the script, on a throwaway repository', () => {
  const dirs: string[] = [];
  afterEach(() => {
    for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
  });

  const run = (cwd: string, ...args: string[]) =>
    spawnSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', ...args], { cwd, encoding: 'utf8' });

  /** A repository with a base commit tagged as the base tag, then one commit for each of the given messages. */
  function repo(commits: { message: string; files: Record<string, string> }[]) {
    const dir = mkdtempSync(join(tmpdir(), 'gedit-changelog-'));
    dirs.push(dir);
    run(dir, 'init', '-q');
    writeFileSync(join(dir, 'CHANGELOG.md'), '# Changelog\n');
    run(dir, 'add', '-A');
    run(dir, 'commit', '-q', '-m', 'Base, free prose');
    run(dir, 'tag', BASE_TAG);
    for (const { message, files } of commits) {
      for (const [name, text] of Object.entries(files)) writeFileSync(join(dir, name), text);
      run(dir, 'add', '-A');
      expect(run(dir, 'commit', '-q', '-m', message).status).toBe(0);
    }
    return dir;
  }

  const script = (cwd: string, ...args: string[]) => spawnSync(process.execPath, [SCRIPT, ...args], { cwd, encoding: 'utf8' });

  it('fails a feat without a changelog change, names the commit, and passes the rest', () => {
    const dir = repo([
      { message: 'docs: a note', files: { 'a.md': 'a' } },
      { message: 'feat(backplot): show the caliper', files: { 'b.ts': 'b' } },
      { message: 'fix: repair the thing', files: { 'c.ts': 'c', 'CHANGELOG.md': '# Changelog\n\n- fixed\n' } },
    ]);
    const result = script(dir);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('feat(backplot): show the caliper');
    expect(result.stderr).toContain('CHANGELOG.md');
    expect(result.stderr).not.toContain('repair the thing');
    expect(result.stderr).not.toContain('docs: a note');
  });

  it('passes when every feat and fix changes the changelog, or says Changelog: none', () => {
    const dir = repo([
      { message: 'feat: a thing', files: { 'a.ts': 'a', 'CHANGELOG.md': '# Changelog\n\n- a\n' } },
      { message: 'fix(tests): a test\n\nChangelog: none', files: { 'b.ts': 'b' } },
      { message: 'refactor: tidy', files: { 'c.ts': 'c' } },
      { message: 'Free prose, as before the rule', files: { 'd.ts': 'd' } },
    ]);
    const result = script(dir);
    expect(result.stderr).toBe('');
    expect(result.status).toBe(0);
  });

  it('passes an empty range, and takes a range as the argument', () => {
    const dir = repo([{ message: 'feat: no entry', files: { 'a.ts': 'a' } }]);
    expect(script(dir, 'HEAD..HEAD').status).toBe(0);
    expect(script(dir, `${BASE_TAG}..HEAD`).status).toBe(1);
  });

  it('exits 2 and says what is missing when the tag or the range is not there', () => {
    const dir = mkdtempSync(join(tmpdir(), 'gedit-changelog-'));
    dirs.push(dir);
    run(dir, 'init', '-q');
    writeFileSync(join(dir, 'a.txt'), 'a');
    run(dir, 'add', '-A');
    run(dir, 'commit', '-q', '-m', 'one');
    const result = script(dir);
    expect(result.status).toBe(2);
    expect(result.stderr).toContain(BASE_TAG);
  });
});

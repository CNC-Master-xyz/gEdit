#!/usr/bin/env node
// Fails when a `feat` or a `fix` commit does not put a line into CHANGELOG.md in the same commit.
//
//   node scripts/check-changelog.mjs                 the commits of v1.2.0..HEAD
//   node scripts/check-changelog.mjs <range>         the commits of a Git range, e.g. origin/main..HEAD
//
// Why: the entries of CHANGELOG.md are written by hand, for the user, in the commit that makes
// the change (see "Commits and the changelog" in CONTRIBUTING.md). A line that is added weeks
// later, from memory, is a line that is missing. This is the check that makes the rule hold.
//
// The rule, per commit (merge commits are not looked at):
//   - The subject is a Conventional Commit of type `feat` or `fix` (`feat: x`, `fix(scope): x`,
//     `feat!: x`, any case): the commit has to change CHANGELOG.md.
//   - The message has a line `Changelog: none` (any case): it passes. This is for a fix that no
//     user can notice, for example the fix of a test.
//   - Any other type (refactor, perf, test, docs, build, ci, chore, style, revert), and any subject
//     that is not a Conventional Commit, passes. All history before 2026-12-10 is free prose.
//
// The decision is `checkCommits`, a pure function; the rest reads Git. Like the other scripts
// here it has no dependency. Exit code 0: all commits pass. 1: a commit fails. 2: Git failed
// (no such range or tag, not a repository).

import { execFileSync } from "node:child_process";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

/** The first release made under this rule. The range starts after it; a later tag would do too. */
export const BASE_TAG = "v1.2.0";

export const CHANGELOG_FILE = "CHANGELOG.md";

/** The types that are a change a user can see. */
export const USER_VISIBLE_TYPES = new Set(["feat", "fix"]);

/**
 * The parts of a Conventional Commit subject (`type(scope)!: description`), or `null` when the
 * subject is not one. Types are not case sensitive.
 * @param {string} subject
 * @returns {{ type: string, scope: string | null, breaking: boolean, description: string } | null}
 */
export function parseSubject(subject) {
  const m = /^([a-z]+)(?:\(([^()\r\n]+)\))?(!)?: (\S.*)$/i.exec(subject.trim());
  if (!m) return null;
  return { type: m[1].toLowerCase(), scope: m[2] ?? null, breaking: m[3] === "!", description: m[4] };
}

/**
 * Whether the message (everything after the subject) has a line `Changelog: none`.
 * @param {string} body
 */
export function hasChangelogNone(body) {
  return /^[ \t]*changelog:[ \t]*none[ \t]*$/im.test(body);
}

/**
 * @typedef {object} Commit
 * @property {string} sha
 * @property {string} subject
 * @property {string} [body]     the message after the subject
 * @property {string[]} [files]  the files the commit changes, forward slashes
 * @property {boolean} [merge]   a merge commit: never checked
 */

/**
 * Whether a commit has to change the changelog: a `feat` or a `fix` that does not say
 * `Changelog: none`. Does not look at the files.
 * @param {Commit} commit
 */
export function needsChangelogEntry(commit) {
  if (commit.merge) return false;
  const parsed = parseSubject(commit.subject);
  if (!parsed || !USER_VISIBLE_TYPES.has(parsed.type)) return false;
  return !hasChangelogNone(commit.body ?? "");
}

/**
 * The commits that break the rule, each with the reason in one sentence.
 * @param {Commit[]} commits
 * @returns {{ sha: string, subject: string, reason: string }[]}
 */
export function checkCommits(commits) {
  /** @type {{ sha: string, subject: string, reason: string }[]} */
  const failures = [];
  for (const commit of commits) {
    if (!needsChangelogEntry(commit)) continue;
    if ((commit.files ?? []).includes(CHANGELOG_FILE)) continue;
    const type = parseSubject(commit.subject)?.type;
    failures.push({
      sha: commit.sha,
      subject: commit.subject,
      reason: `a ${type} commit has to add a line under "Unreleased" in ${CHANGELOG_FILE}, or its message needs the line "Changelog: none"`,
    });
  }
  return failures;
}

/**
 * @param {string[]} args
 * @param {string} [cwd]
 */
function git(args, cwd) {
  return execFileSync("git", args, { cwd, encoding: "utf8", maxBuffer: 256 * 1024 * 1024, stdio: ["ignore", "pipe", "pipe"] });
}

/**
 * The commits of a range, without merge commits. The files are read only for the commits that
 * have to change the changelog, so a long range stays cheap.
 * @param {string} range
 * @param {string} [cwd]
 * @returns {Commit[]}
 */
export function readCommits(range, cwd) {
  const shas = git(["rev-list", "--no-merges", "--reverse", range], cwd).split("\n").filter(Boolean);
  return shas.map((sha) => {
    // %s is the subject, %b the rest of the message; the NUL splits them.
    const [subject = "", ...rest] = git(["show", "-s", "--format=%s%x00%b", sha], cwd).split("\0");
    /** @type {Commit} */
    const commit = { sha, subject: subject.trim(), body: rest.join("\0") };
    if (needsChangelogEntry(commit)) {
      commit.files = git(["diff-tree", "--root", "--no-commit-id", "--name-only", "-r", "-z", sha], cwd).split("\0").filter(Boolean);
    }
    return commit;
  });
}

/** @param {string[]} argv */
function main(argv) {
  const args = argv.slice(2);
  const unknown = args.filter((arg) => arg.startsWith("-"));
  if (unknown.length > 0 || args.length > 1) {
    console.error("usage: check-changelog.mjs [<git range>]   (default: " + `${BASE_TAG}..HEAD)`);
    return 2;
  }
  const range = args[0] ?? `${BASE_TAG}..HEAD`;
  /** @type {Commit[]} */
  let commits;
  try {
    commits = readCommits(range);
  } catch (err) {
    const detail = err instanceof Error && "stderr" in err ? String(err.stderr).trim() : String(err);
    console.error(`could not read the commits of ${range} from Git: ${detail}`);
    if (range.startsWith(`${BASE_TAG}..`)) {
      console.error(`The tag ${BASE_TAG} has to be there: in CI the checkout needs fetch-depth: 0, and locally \`git fetch --tags\`.`);
    }
    return 2;
  }
  const failures = checkCommits(commits);
  if (failures.length > 0) {
    for (const { sha, subject, reason } of failures) console.error(`${sha.slice(0, 10)} ${subject}\n  ${reason}`);
    console.error(`${failures.length} commit(s) in ${range} change what a user sees and not ${CHANGELOG_FILE}.`);
    return 1;
  }
  const visible = commits.filter(needsChangelogEntry).length;
  console.log(`${commits.length} commit(s) in ${range}; ${visible} of them need a changelog line, and each has one.`);
  return 0;
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) process.exit(main(process.argv));

#!/usr/bin/env node
// Says whether a pull request changes documentation only, so that ci.yml can leave out the jobs
// that build the app (the job `changes` of the workflow; the macOS runners are few).
//
// Documentation is `docs/**` and the Markdown files in the root, nothing else. Anything this
// script is not sure about is code: another event than a pull request, a checkout that is not
// the merge commit of one, an empty list of paths.
//
// Usage: node scripts/ci-docs-only.mjs   (in a checkout of the merge commit, depth 2 or more)
// Writes `code=false` (documentation only) or `code=true` to $GITHUB_OUTPUT and prints it.
// Exit code 1 when git fails; the jobs that build then run all the same.

import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** @param {string} path a path as git lists it, from the root of the repository */
const isDocsPath = (path) => path.startsWith("docs/") || /^[^/]+\.md$/.test(path);

/** @param {readonly string[]} paths every path the pull request touches, the old names of moved files included */
export function isDocsOnly(paths) {
  return paths.length > 0 && paths.every(isDocsPath);
}

/**
 * The paths the merge commit at HEAD changes against its first parent (the base branch), or
 * `null` when HEAD is not a merge commit.
 * @param {string} [cwd]
 */
export function mergedPaths(cwd) {
  const git = (/** @type {string[]} */ ...args) => execFileSync("git", args, { cwd, encoding: "utf8", maxBuffer: 1 << 26 });
  const parents = git("rev-list", "--parents", "-n", "1", "HEAD").trim().split(" ").length - 1;
  if (parents !== 2) return null;
  // --no-renames: a file moved from the code into docs/ has to show its old name too.
  return git("diff", "--name-only", "--no-renames", "-z", "HEAD^1", "HEAD").split("\0").filter(Boolean);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const paths = process.env.GITHUB_EVENT_NAME === "pull_request" ? mergedPaths() : null;
  const code = paths === null || !isDocsOnly(paths);
  if (paths !== null) console.log(paths.join("\n"));
  console.log(`code=${code}`);
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `code=${code}\n`);
}

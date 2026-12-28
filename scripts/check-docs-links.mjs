#!/usr/bin/env node
// Fails when a relative link in a Markdown file of the repository leads nowhere: the
// target file or folder does not exist, or the `#anchor` names a heading the target
// does not have.
//
//   node scripts/check-docs-links.mjs                  every Markdown file of the repository
//   node scripts/check-docs-links.mjs --root <folder>  every Markdown file under a folder (not a Git checkout)
//   node scripts/check-docs-links.mjs <file|folder…>   just these (the targets are still looked up in the whole repository)
//
// Why a script: the documents cite each other a great deal (the plans by section, the user
// guide by page and heading), and a heading that is renamed or a file that is moved breaks
// those links without any build noticing. GitHub shows the dead link as a page that is not
// there, or a page that opens at the top. This reads the files itself and runs the same on
// Linux, macOS and Windows with Node alone (no dependency, like the other scripts here).
//
// What is checked: inline links and images `[text](target)`, and reference definitions
// `[id]: target`. A target is a path relative to the file (or to the repository root when it
// starts with `/`), with an optional `#anchor`. The path must be a tracked file or a folder
// that holds one (files that are new and not ignored by Git count too, so a page can be
// checked before it is committed). The anchor is checked when the target is a Markdown file:
// it must be the anchor of one of its headings (GitHub's rule, see `slugOf`; a heading that
// occurs twice gets `-1`, `-2` ... behind it) or an explicit `<a id="…">` / `<a name="…">`.
// A link to another kind of file may carry an anchor (`file.ts#L88`, a line); that is not checked.
//
// What is left out: code blocks (fenced) and inline code, absolute URLs (`https:`, `mailto:`
// and every other scheme), HTML comments, `tests/fixtures/**` and `node_modules` (files whose
// bytes are exact on purpose), and `FROZEN`, the few records kept as they were written.
//
// Output: one line `file:line: target: reason` per broken link on stderr, exit code 1; or a
// one-line summary on stdout and exit code 0. Exit code 2: a file could not be read.

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, posix, relative, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");

/**
 * Records that are kept exactly as they were written, so their links are what they were at
 * the time (relative to another folder): never checked. Each has a reason.
 */
export const FROZEN = new Set([
  // The old TODO.md, moved unchanged from the repository root; its links are written from there.
  "docs/planning/archive/todo-2026-10.md",
  // The last TODO.md, moved unchanged when its open items went to the roadmap (2026-12-28).
  "docs/planning/archive/todo-2026-12.md",
]);

/** @param {string} relPath forward slashes */
export function isLeftOut(relPath) {
  return relPath.startsWith("tests/fixtures/") || relPath.split("/").includes("node_modules") || FROZEN.has(relPath);
}

/**
 * The anchor GitHub gives a heading: the text as shown (no inline markup), lower case,
 * everything dropped but letters, marks, digits, `_`, `-` and spaces, spaces turned into `-`.
 * @param {string} headingText the heading's Markdown, without the leading `#`s
 */
export function slugOf(headingText) {
  const shown = headingText
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, "$1") // an image: its alt text
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1") // a link: its text
    .replace(/\[([^\]]*)\]\[[^\]]*\]/g, "$1") // a reference link: its text
    .replace(/<[^>]*>/g, "") // an inline HTML tag
    .replace(/`+/g, "") // the marks of inline code (its content stays)
    .replace(/(^|[^\p{L}\p{N}])_+([^_]+?)_+(?=[^\p{L}\p{N}]|$)/gu, "$1$2") // _emphasis_: the underscores are markup
    .replace(/&amp;/g, "&")
    .trim();
  return shown
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\p{Pc}\- ]/gu, "")
    .replace(/ /g, "-");
}

/**
 * Lines of a Markdown text that count as prose: not inside a fenced code block or an HTML
 * comment. Returns, for each line, the text to scan (or `null` for a line that is left out).
 * @param {string} text
 * @returns {(string | null)[]}
 */
export function proseLines(text) {
  const lines = text.split(/\r?\n/);
  /** @type {(string | null)[]} */
  const out = [];
  /** @type {{ char: string, length: number } | null} */
  let fence = null;
  let inComment = false;
  for (const raw of lines) {
    if (fence) {
      const close = raw.match(/^ {0,3}(`{3,}|~{3,})\s*$/);
      if (close && close[1][0] === fence.char && close[1].length >= fence.length) fence = null;
      out.push(null);
      continue;
    }
    const open = raw.match(/^ {0,3}(`{3,}|~{3,})(.*)$/);
    if (open && !(open[1][0] === "`" && open[2].includes("`"))) {
      fence = { char: open[1][0], length: open[1].length };
      out.push(null);
      continue;
    }
    let line = raw;
    if (inComment) {
      const end = line.indexOf("-->");
      if (end < 0) {
        out.push(null);
        continue;
      }
      line = " ".repeat(end + 3) + line.slice(end + 3);
      inComment = false;
    }
    // Whole comments on a line, then one that stays open.
    line = line.replace(/<!--.*?-->/g, (m) => " ".repeat(m.length));
    const start = line.indexOf("<!--");
    if (start >= 0) {
      line = line.slice(0, start);
      inComment = true;
    }
    out.push(line);
  }
  return out;
}

/**
 * The line with every inline code span replaced by spaces (same length).
 * @param {string} line
 */
export function withoutInlineCode(line) {
  let out = "";
  let i = 0;
  while (i < line.length) {
    if (line[i] !== "`") {
      out += line[i++];
      continue;
    }
    let run = 0;
    while (line[i + run] === "`") run++;
    const mark = "`".repeat(run);
    // The closing run must be exactly as long.
    let search = i + run;
    let close = -1;
    while (search < line.length) {
      const at = line.indexOf(mark, search);
      if (at < 0) break;
      let end = at + run;
      if (line[at - 1] !== "`" && line[end] !== "`") {
        close = at;
        break;
      }
      while (line[end] === "`") end++;
      search = end;
    }
    if (close < 0) {
      out += mark; // no closing run: literal backticks
      i += run;
    } else {
      out += " ".repeat(close + run - i);
      i = close + run;
    }
  }
  return out;
}

/**
 * The link targets of a Markdown text, each with its 1-based line.
 * @param {string} text
 * @returns {{ line: number, target: string }[]}
 */
export function linksIn(text) {
  /** @type {{ line: number, target: string }[]} */
  const found = [];
  proseLines(text).forEach((prose, index) => {
    if (prose === null) return;
    const line = withoutInlineCode(prose);
    // A reference definition: `[id]: target "title"`.
    const definition = line.match(/^ {0,3}\[[^\]]+\]:\s*(<[^>]*>|\S+)/);
    if (definition) found.push({ line: index + 1, target: definition[1].replace(/^<|>$/g, "") });
    // Inline links and images: `](target "title")`.
    let at = 0;
    for (;;) {
      const open = line.indexOf("](", at);
      if (open < 0) break;
      let i = open + 2;
      while (line[i] === " ") i++;
      let target = "";
      let end = i;
      if (line[i] === "<") {
        const close = line.indexOf(">", i);
        if (close < 0) {
          at = open + 2;
          continue;
        }
        target = line.slice(i + 1, close);
        end = close + 1;
      } else {
        let depth = 0;
        while (end < line.length) {
          const ch = line[end];
          if (ch === "\\") {
            end += 2;
            continue;
          }
          if (ch === "(") depth++;
          else if (ch === ")") {
            if (depth === 0) break;
            depth--;
          } else if (/\s/.test(ch) && depth === 0) break;
          end++;
        }
        target = line.slice(i, end);
      }
      if (target !== "") found.push({ line: index + 1, target: target.replace(/\\([()[\]])/g, "$1") });
      at = Math.max(end, open + 2);
    }
  });
  return found;
}

/**
 * The anchors a Markdown text offers: its headings (GitHub's rule, with `-1`, `-2` behind a
 * heading that occurs again) and its explicit `<a id>` / `<a name>` anchors.
 * @param {string} text
 * @returns {Set<string>} lower case
 */
export function anchorsIn(text) {
  /** @type {Set<string>} */
  const anchors = new Set();
  /** @type {Map<string, number>} */
  const seen = new Map();
  const add = (/** @type {string} */ headingText) => {
    const slug = slugOf(headingText);
    const count = seen.get(slug) ?? 0;
    seen.set(slug, count + 1);
    anchors.add(count === 0 ? slug : `${slug}-${count}`);
  };
  const lines = proseLines(text);
  lines.forEach((line, index) => {
    if (line === null) return;
    const atx = line.match(/^ {0,3}#{1,6}[ \t]+(.*?)(?:[ \t]+#+)?[ \t]*$/);
    if (atx) add(atx[1]);
    else if (/^ {0,3}#{1,6}[ \t]*$/.test(line)) add("");
    else if (/^ {0,3}(=+|-+)[ \t]*$/.test(line) && index > 0) {
      // A setext heading: a plain paragraph line over `===` or `---`.
      const above = lines[index - 1];
      if (above !== null && above.trim() !== "" && !/^ {0,3}([#>|*+-]|\d+[.)]|<)/.test(above) && !/^ {4}/.test(above)) add(above);
    }
    for (const m of line.matchAll(/<a\s[^>]*?\b(?:id|name)\s*=\s*["']([^"']+)["']/gi)) anchors.add(m[1].toLowerCase());
    for (const m of line.matchAll(/<[a-z][a-z0-9]*\s[^>]*?\bid\s*=\s*["']([^"']+)["']/gi)) anchors.add(m[1].toLowerCase());
  });
  return anchors;
}

/** @param {string} target */
function hasScheme(target) {
  return /^[a-z][a-z0-9+.-]*:/i.test(target) || target.startsWith("//");
}

/** @param {string} value */
function decode(value) {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

/**
 * The broken links of one Markdown file.
 * @param {string} relPath  forward slashes, relative to the root
 * @param {string} text
 * @param {{ has: (path: string) => boolean, isFolder: (path: string) => boolean, anchors: (path: string) => Set<string> | null }} repo
 * @returns {{ checked: number, problems: string[] }}
 */
export function checkText(relPath, text, repo) {
  /** @type {string[]} */
  const problems = [];
  let checked = 0;
  for (const { line, target } of linksIn(text)) {
    if (hasScheme(target)) continue;
    checked++;
    const hash = target.indexOf("#");
    const rawPath = hash < 0 ? target : target.slice(0, hash);
    const anchor = hash < 0 ? "" : decode(target.slice(hash + 1));
    const path = decode(rawPath.replace(/\?.*$/, ""));
    /** @type {string} */
    let resolved;
    if (path === "") resolved = relPath;
    else if (path.startsWith("/")) resolved = posix.normalize(path.slice(1));
    else resolved = posix.normalize(posix.join(posix.dirname(relPath), path));
    const bad = (/** @type {string} */ reason) => problems.push(`${relPath}:${line}: ${target}: ${reason}`);
    if (resolved.startsWith("../") || resolved === "..") {
      bad("leaves the repository");
      continue;
    }
    resolved = resolved.replace(/\/$/, "");
    if (resolved === "" || resolved === ".") continue; // the repository root
    if (!repo.has(resolved)) {
      if (repo.isFolder(resolved)) continue; // a folder: GitHub shows its listing
      bad("no such file");
      continue;
    }
    if (anchor === "" || !/\.(md|markdown)$/i.test(resolved)) continue;
    const anchors = repo.anchors(resolved);
    if (anchors && !anchors.has(anchor.toLowerCase())) bad(`no heading with the anchor #${anchor} in ${resolved}`);
  }
  return { checked, problems };
}

/**
 * Tracked files, and new ones Git does not ignore.
 * @param {string} root
 */
function gitFiles(root) {
  const out = execFileSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard"], {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
  });
  return out.split("\0").filter(Boolean);
}

const SKIP_FOLDERS = new Set([".git", "node_modules", "target", "build", ".svelte-kit", ".perf"]);

/**
 * @param {string} root
 * @param {string} [dir]
 * @returns {string[]}
 */
function walk(root, dir = root) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return SKIP_FOLDERS.has(entry.name) ? [] : walk(root, path);
    return entry.isFile() ? [relative(root, path).split(sep).join("/")] : [];
  });
}

/**
 * Checks Markdown files under `root`.
 * @param {string} root
 * @param {string[]} allFiles  every file of the repository (the link targets), forward slashes
 * @param {string[]} markdown  the Markdown files to check
 * @returns {{ problems: string[], files: number, links: number, unreadable: string[] }}
 */
export function checkFiles(root, allFiles, markdown) {
  const fileSet = new Set(allFiles);
  const folders = new Set();
  for (const file of allFiles) {
    for (let at = file.lastIndexOf("/"); at > 0; at = file.lastIndexOf("/", at - 1)) folders.add(file.slice(0, at));
  }
  /** @type {Map<string, Set<string> | null>} */
  const anchorCache = new Map();
  /** @type {string[]} */
  const unreadable = [];
  const read = (/** @type {string} */ rel) => {
    try {
      return readFileSync(join(root, rel), "utf8");
    } catch (err) {
      unreadable.push(`${rel}: ${err instanceof Error ? err.message : String(err)}`);
      return null;
    }
  };
  const repo = {
    has: (/** @type {string} */ path) => fileSet.has(path),
    isFolder: (/** @type {string} */ path) => folders.has(path),
    anchors: (/** @type {string} */ path) => {
      if (!anchorCache.has(path)) {
        const text = read(path);
        anchorCache.set(path, text === null ? null : anchorsIn(text));
      }
      return anchorCache.get(path) ?? null;
    },
  };
  /** @type {string[]} */
  const problems = [];
  let files = 0;
  let links = 0;
  for (const rel of markdown) {
    if (isLeftOut(rel) || !existsSync(join(root, rel))) continue;
    const text = read(rel);
    if (text === null) continue;
    files++;
    const result = checkText(rel, text, repo);
    links += result.checked;
    problems.push(...result.problems);
  }
  return { problems, files, links, unreadable };
}

const MARKDOWN = /\.(md|markdown)$/i;

/** @param {string[]} argv */
function main(argv) {
  const args = argv.slice(2);
  let root = repoRoot;
  const rootAt = args.indexOf("--root");
  if (rootAt >= 0) {
    root = resolve(args[rootAt + 1] ?? ".");
    args.splice(rootAt, 2);
  }
  const unknown = args.filter((arg) => arg.startsWith("--"));
  if (unknown.length > 0) {
    console.error(`unknown option ${unknown[0]}; usage: check-docs-links.mjs [--root <folder>] [file|folder…]`);
    return 2;
  }
  const allFiles = rootAt >= 0 ? walk(root) : gitFiles(root);
  /** @type {string[]} */
  let markdown;
  if (args.length === 0) {
    markdown = allFiles.filter((file) => MARKDOWN.test(file));
  } else {
    markdown = args.flatMap((arg) => {
      const rel = relative(root, resolve(arg)).split(sep).join("/");
      const isFolder = existsSync(resolve(arg)) && statSync(resolve(arg)).isDirectory();
      return isFolder ? allFiles.filter((file) => file.startsWith(`${rel}/`) && MARKDOWN.test(file)) : [rel];
    });
  }
  const { problems, files, links, unreadable } = checkFiles(root, allFiles, markdown);
  for (const line of unreadable) console.error(`could not read ${line}`);
  if (unreadable.length > 0) return 2;
  if (problems.length > 0) {
    for (const line of problems) console.error(line);
    console.error(`${problems.length} broken link(s) in ${files} Markdown file(s).`);
    return 1;
  }
  console.log(`All ${links} relative links in ${files} Markdown files resolve.`);
  return 0;
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) process.exit(main(process.argv));

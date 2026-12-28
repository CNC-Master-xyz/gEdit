// 5f-11: the Linux packages make gEdit a program for NC files. A bundle is only built in CI, so
// this checks what goes into it: the file type the packages install, the desktop entry and the
// configuration that names both. It does not show what a desktop does with them.

import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const file = (path: string): string => fileURLToPath(new URL(`../../src-tauri/${path}`, import.meta.url));
const read = (path: string): string => readFileSync(file(path), 'utf8');
const json = <T>(path: string): T => JSON.parse(read(path)) as T;

interface Package {
  desktopTemplate?: string;
  files?: Record<string, string>;
}
const linux = json<{ bundle?: { linux?: { deb?: Package; rpm?: Package; appimage?: Package } } }>('tauri.linux.conf.json').bundle?.linux ?? {};
const config = json<{ bundle: { fileAssociations: { ext: string[] }[] } }>('tauri.conf.json');
const INSTALLED = '/usr/share/mime/packages/com.pburg.gedit.xml';

describe('the NC file type of the Linux packages', () => {
  it('is installed by the deb, the rpm and the AppImage', () => {
    for (const kind of ['deb', 'rpm', 'appimage'] as const) {
      const source = linux[kind]?.files?.[INSTALLED];
      expect(source, kind).toBeDefined();
      expect(existsSync(file(source!)), `${kind}: ${source}`).toBe(true);
    }
  });

  it('has a glob for every extension gEdit offers itself for on the other systems', () => {
    const xml = read(linux.deb!.files![INSTALLED]);
    const globs = [...xml.matchAll(/<glob pattern="\*\.([a-z]+)"/g)].map((m) => m[1]).sort();
    expect(globs).toEqual(config.bundle.fileAssociations.flatMap((a) => a.ext).sort());
    // `.nc` is netCDF's at the default weight of 50.
    expect(xml).toContain('<glob pattern="*.nc" weight="60"/>');
    // `.i` is a second choice, as with the rank Alternate on macOS.
    expect(xml).toContain('<glob pattern="*.i" weight="40"/>');
    expect(xml).toContain('<sub-class-of type="text/plain"/>');
  });

  it('is what the desktop entry opens, with file names and in a category', () => {
    const type = /<mime-type type="([^"]+)"/.exec(read(linux.deb!.files![INSTALLED]))![1];
    for (const kind of ['deb', 'rpm'] as const) {
      // The AppImage is made from the deb's tree, and so with the deb's desktop entry.
      const lines = read(linux[kind]!.desktopTemplate!).split('\n');
      expect(lines, kind).toContain(`MimeType=${type};`);
      // %F: file names. %U would hand over file:// addresses, which gEdit does not take.
      expect(lines, kind).toContain('Exec={{exec}} %F');
      expect(lines.find((l) => l.startsWith('Categories='))).toBe('Categories=Utility;TextEditor;');
    }
  });
});

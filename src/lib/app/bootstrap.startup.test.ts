// Start-up, the round trips in a row (CODE-4, 5f-06): the real user-config and key services
// behind the real start-up order, with every call to the backend taking one round trip of fake
// time. What is measured is how many round trips are waited for one after the other before the
// contributions load; how long a real round trip, a folder read or a language set takes is not.

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { writable } from 'svelte/store';
import { createStartApp, type BootstrapDeps } from './bootstrap';
import { createUserKeys } from './keys/userKeys';
import { createUserConfig } from './userConfig';
import type { ConfigPaths } from '$lib/platform/commands';

const TRIP = 100;

/** One start; answers what happened, with the fake time of each event. */
function start(readAhead: boolean) {
  const log: string[] = [];
  const at = (name: string): void => void log.push(`${Date.now()} ${name}`);
  /** A backend call: asked now, answered one round trip later. */
  const call = <T>(name: string, value: T): Promise<T> => {
    at(`ask ${name}`);
    return new Promise((resolve) => setTimeout(() => resolve(value), TRIP));
  };

  const userConfig = createUserConfig({
    available: () => true,
    list: (kind) => call(`list ${kind}`, [{ name: 'shop.json', text: '{}', error: null }]),
    listPackageFiles: (kind) => call(`package files ${kind}`, []),
    listPackages: () => call('packages', { folder: '', packages: [], problems: [] }),
    codes: { reload: () => (at('apply codes'), []) },
    profiles: { reload: () => (at('apply profiles'), []), get: () => undefined, detect: () => '', defaultId: () => '' },
    docs: () => [],
    text: () => '',
    setProfile: () => {},
    status: () => {},
    report: () => {},
    paths: writable<ConfigPaths | null>(null),
    caseInsensitivePaths: false,
    backslashSeparator: false,
  });
  const userKeys = createUserKeys({
    load: () => call('keys', { keybindings: { $version: 1, bindings: {} }, error: null, readOnly: false }),
    save: () => Promise.resolve(),
    declared: () => [],
    apply: () => at('apply keys'),
    show: () => {},
    isMac: true,
    available: true,
  });

  let config: Promise<unknown> | undefined;
  const deps: BootstrapDeps = {
    setContextProvider: () => {},
    commandContext: () => ({}) as never,
    readAhead: () => {
      if (!readAhead) return;
      userConfig.readAhead();
      userKeys.readAhead();
    },
    // `config_load`: settings, state and machines in one answer; the two below read its memo.
    loadSettings: async () => {
      config = call('config', null);
      await config;
      at('settings in');
    },
    activateLanguage: async () => at('language in'),
    loadUiState: () => config!,
    loadUserConfig: () => userConfig.load(),
    loadMachines: async () => {
      await config;
      at('apply machines');
    },
    loadUserKeys: () => userKeys.load(),
    startChannels: () => () => {},
    loadContributions: async () => {
      at('contributions');
      return () => {};
    },
    installDispatcher: () => () => {},
    watchContext: () => () => {},
    notifyContextChanged: () => {},
    monacoReady: () => new Promise(() => {}),
    installMonacoBridge: () => () => {},
    installTestHook: () => {},
    buildTestHook: () => ({}) as never,
    checkPython: async () => {},
    setReady: () => {},
  };
  return { log, run: createStartApp(deps) };
}

async function measure(readAhead: boolean) {
  const s = start(readAhead);
  const started = s.run();
  await vi.advanceTimersByTimeAsync(TRIP * 10);
  await started;
  const events = s.log.map((entry) => ({ at: Number(entry.slice(0, entry.indexOf(' '))), name: entry.slice(entry.indexOf(' ') + 1) }));
  const time = events.find((e) => e.name === 'contributions')!.at;
  return { trips: time / TRIP, events, names: events.map((e) => e.name) };
}

describe('start-up round trips', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(0);
  });
  afterEach(() => void vi.useRealTimers());

  it('waits for one round trip before the contributions load, where it waited for two', async () => {
    vi.setSystemTime(0);
    const before = await measure(false);
    vi.setSystemTime(0);
    const after = await measure(true);
    expect(before.trips).toBe(2);
    expect(after.trips).toBe(1);
  });

  it('asks for everything at once and applies it in the order it did', async () => {
    const { events, names } = await measure(true);
    expect(events.filter((e) => e.name.startsWith('ask ')).map((e) => e.at)).toEqual(new Array(7).fill(0));
    // Nothing is applied before the settings and the language; codes before profiles, and the
    // profiles before the machines (AD-29).
    const order = ['settings in', 'language in', 'apply codes', 'apply profiles', 'apply machines', 'contributions'];
    expect(order.map((name) => names.indexOf(name))).toEqual(order.map((name) => names.indexOf(name)).sort((a, b) => a - b));
    expect(names.indexOf('language in')).toBeLessThan(names.indexOf('apply keys'));
    expect(names.indexOf('apply keys')).toBeLessThan(names.indexOf('contributions'));
  });
});

// Startup (plan §5 WP1.5, P2): the fixed order of the seven steps, the disposer, and the
// two pieces that can be checked against the real singletons in node - the command
// context and the test hook - before any document or editor exists.

import { describe, expect, it, vi } from 'vitest';
import {
  buildTestHook,
  commandContext,
  createStartApp,
  type BootstrapDeps,
} from './bootstrap';
import type { CommandContext, Disposable } from '$lib/app/types';

const CONTEXT: CommandContext = {
  activeDocId: 'd1',
  profileId: 'fanuc-gcode',
  hasSelection: false,
  editorFocused: true,
  compareOpen: false,
  modalOpen: false,
  scriptRunning: false,
};

const MONACO = { editor: {} } as never;

interface Harness {
  log: string[];
  deps: BootstrapDeps;
  resolveMonaco: (value?: unknown) => void;
  rejectMonaco: (err: unknown) => void;
}

function harness(over: Partial<BootstrapDeps> = {}): Harness {
  const log: string[] = [];
  let resolveMonaco!: (value?: unknown) => void;
  let rejectMonaco!: (err: unknown) => void;
  const monaco = new Promise<typeof MONACO>((resolve, reject) => {
    resolveMonaco = () => resolve(MONACO);
    rejectMonaco = reject;
  });
  const step = (name: string): Disposable => {
    log.push(name);
    return () => log.push(`dispose ${name}`);
  };

  const deps: BootstrapDeps = {
    setContextProvider: () => log.push('setContextProvider'),
    commandContext: () => CONTEXT,
    readAhead: () => void log.push('readAhead'),
    loadSettings: async () => log.push('loadSettings'),
    activateLanguage: async () => log.push('activateLanguage'),
    loadUiState: async () => log.push('loadUiState'),
    loadUserConfig: async () => log.push('loadUserConfig'),
    loadMachines: async () => log.push('loadMachines'),
    loadUserKeys: async () => log.push('loadUserKeys'),
    startChannels: () => step('startChannels'),
    loadContributions: async () => step('loadContributions'),
    installDispatcher: () => step('installDispatcher'),
    watchContext: () => step('watchContext'),
    notifyContextChanged: () => log.push('notifyContextChanged'),
    monacoReady: () => monaco,
    installMonacoBridge: () => step('installMonacoBridge'),
    installTestHook: () => log.push('installTestHook'),
    buildTestHook: (ready) => ({
      ready,
      version: '0.0.0-test',
      text: () => '',
      cursor: () => ({ line: 1, column: 1 }),
      activeProfile: () => '',
      setProfile: () => {},
    }),
    checkPython: async () => log.push('checkPython'),
    setReady: (value) => log.push(`ready=${value}`),
    ...over,
  };
  return { log, deps, resolveMonaco, rejectMonaco };
}

describe('startApp', () => {
  it('runs the steps in the order the plan fixes', async () => {
    const h = harness();
    await createStartApp(h.deps)();
    expect(h.log).toEqual([
      'setContextProvider',
      'readAhead',
      'loadSettings',
      'activateLanguage',
      'loadUiState',
      'loadUserConfig',
      'loadUserKeys',
      'loadMachines',
      'startChannels',
      'loadContributions',
      'installDispatcher',
      'watchContext',
      'installTestHook',
      'checkPython',
    ]);
    h.resolveMonaco();
    await vi.waitFor(() => expect(h.log).toContain('ready=true'));
    expect(h.log.slice(-2)).toEqual(['installMonacoBridge', 'ready=true']);
  });

  // P4.37 (§6.9 rule 39): the first messages are already in the right language, so the set is awaited
  // before the user files are applied (they are only asked for earlier) and before the commands, ribbon and panels are registered.
  it('waits for the language set before anything else is read or registered', async () => {
    let finish!: () => void;
    const slow = new Promise<void>((resolve) => (finish = resolve));
    const h = harness({
      activateLanguage: async () => {
        h.log.push('activateLanguage start');
        await slow;
        h.log.push('activateLanguage done');
      },
    });
    const started = createStartApp(h.deps)();
    await vi.waitFor(() => expect(h.log).toContain('activateLanguage start'));
    // Nothing after the language has run while the set is still loading.
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(h.log).toEqual(['setContextProvider', 'readAhead', 'loadSettings', 'activateLanguage start']);
    finish();
    await started;
    const at = (name: string): number => h.log.indexOf(name);
    expect(at('activateLanguage done')).toBeGreaterThan(-1);
    expect(at('activateLanguage done')).toBeLessThan(at('loadUiState'));
    expect(at('activateLanguage done')).toBeLessThan(at('loadContributions'));
  });

  it('does not wait for Monaco before it returns', async () => {
    const h = harness();
    // The editor only attaches once the shell has mounted, so awaiting Monaco first
    // would deadlock the shell that is calling this.
    await expect(createStartApp(h.deps)()).resolves.toBeTypeOf('function');
    expect(h.log).not.toContain('ready=true');
  });

  // Step 7 (P5): the probe spawns a process. It is fired, never awaited — an interpreter
  // that takes ten seconds to answer must not hold up `data-ready`.
  it('does not wait for the Python check', async () => {
    const h = harness({ checkPython: () => new Promise(() => {}) });
    await expect(createStartApp(h.deps)()).resolves.toBeTypeOf('function');
    h.resolveMonaco();
    await vi.waitFor(() => expect(h.log).toContain('ready=true'));
  });

  // And it still happens when Monaco never loads: "is there a Python" is shell state, so
  // the script commands must be able to say why they are disabled without an editor.
  it('probes Python even when Monaco fails', async () => {
    const h = harness();
    const dispose = await createStartApp(h.deps)();
    h.rejectMonaco(new Error('no worker'));
    await vi.waitFor(() => expect(h.log).toContain('checkPython'));
    expect(h.log).not.toContain('ready=true');
    dispose();
  });

  it('logs a rejected Python check and starts anyway', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const h = harness({ checkPython: () => Promise.reject(new Error('no such command')) });
    await createStartApp(h.deps)();
    await vi.waitFor(() => expect(error).toHaveBeenCalledOnce());
    expect(h.log).toContain('installTestHook');
    error.mockRestore();
  });

  it('resolves the hook promise when the editor is up', async () => {
    let ready: Promise<void> | undefined;
    const h = harness({
      buildTestHook: (p) => {
        ready = p;
        return {
          ready: p,
          version: '0.0.0-test',
          text: () => '',
          cursor: () => ({ line: 1, column: 1 }),
          activeProfile: () => '',
          setProfile: () => {},
        };
      },
    });
    await createStartApp(h.deps)();
    h.resolveMonaco();
    await expect(ready).resolves.toBeUndefined();
  });

  it('keeps the shell usable and `ready` false when Monaco fails', async () => {
    let ready: Promise<void> | undefined;
    const h = harness({
      buildTestHook: (p) => {
        ready = p;
        return {
          ready: p,
          version: '0.0.0-test',
          text: () => '',
          cursor: () => ({ line: 1, column: 1 }),
          activeProfile: () => '',
          setProfile: () => {},
        };
      },
    });
    const dispose = await createStartApp(h.deps)();
    h.rejectMonaco(new Error('no worker'));
    await expect(ready).rejects.toThrow('no worker');
    expect(h.log).not.toContain('ready=true');
    expect(h.log).toContain('installTestHook');
    dispose();
  });

  it('tears every step down again, newest first, and is safe to call twice', async () => {
    const h = harness();
    const dispose = await createStartApp(h.deps)();
    h.resolveMonaco();
    await vi.waitFor(() => expect(h.log).toContain('ready=true'));
    h.log.length = 0;
    dispose();
    dispose();
    expect(h.log).toEqual([
      'ready=false',
      'dispose installMonacoBridge',
      'dispose watchContext',
      'dispose installDispatcher',
      'dispose loadContributions',
      'dispose startChannels',
      'setContextProvider',
    ]);
  });

  // WY-CODE-4: the user files and the key bindings go out together; the machines still wait for
  // the user files (a machine whose base is a user profile is valid at the first open).
  it('starts the key bindings together with the user files, and the machines after the user files', async () => {
    const log: string[] = [];
    let finishConfig!: () => void;
    const slowConfig = new Promise<void>((resolve) => (finishConfig = resolve));
    const h = harness({
      loadUserConfig: async () => {
        log.push('config start');
        await slowConfig;
        log.push('config done');
      },
      loadUserKeys: async () => {
        log.push('keys start');
        await Promise.resolve();
        log.push('keys done');
      },
      loadMachines: async () => void log.push('machines start'),
    });
    const started = createStartApp(h.deps)();
    await vi.waitFor(() => expect(log).toContain('keys done'));
    // Both calls are out and the keys are in while the user files are still being listed.
    expect(log.slice(0, 2)).toEqual(['config start', 'keys start']);
    expect(log).not.toContain('machines start');
    finishConfig();
    await started;
    expect(log.indexOf('machines start')).toBeGreaterThan(log.indexOf('config done'));
    expect(h.log).toContain('loadContributions');
  });

  // A config folder that cannot be read must not cost the user their editor.
  it('starts anyway when the persisted state cannot be read', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const h = harness({
      loadSettings: () => Promise.reject(new Error('EACCES settings.json')),
      loadUiState: () => Promise.reject(new Error('EACCES state.json')),
      loadUserConfig: () => Promise.reject(new Error('EACCES profiles')),
      loadMachines: () => Promise.reject(new Error('EACCES machines.json')),
      activateLanguage: () => Promise.reject(new Error('no message set')),
      loadUserKeys: () => Promise.reject(new Error('EACCES keybindings.json')),
    });
    await createStartApp(h.deps)();
    expect(h.log).toContain('loadContributions');
    expect(error).toHaveBeenCalledTimes(6);
    error.mockRestore();
  });

  it('disposes a bridge that arrives after the shutdown', async () => {
    const h = harness();
    const dispose = await createStartApp(h.deps)();
    dispose();
    h.log.length = 0;
    h.resolveMonaco();
    await vi.waitFor(() => expect(h.log).toContain('dispose installMonacoBridge'));
    expect(h.log).not.toContain('ready=true');
  });
});

describe('commandContext', () => {
  it('reports an empty app before anything is open', () => {
    expect(commandContext()).toEqual({
      activeDocId: null,
      profileId: null,
      hasSelection: false,
      editorFocused: false,
      compareOpen: false,
      modalOpen: false,
      scriptRunning: false,
    });
  });
});

describe('buildTestHook', () => {
  const hook = buildTestHook(Promise.resolve());

  it('answers with neutral values while no document is open', () => {
    expect(hook.text()).toBe('');
    expect(hook.cursor()).toEqual({ line: 1, column: 1 });
    expect(hook.activeProfile()).toBe('');
  });

  it('exposes the service aggregate', () => {
    expect(hook.ctx?.commands).toBeDefined();
    expect(hook.ctx?.layout).toBeDefined();
  });

  it('refuses an unknown profile', () => {
    expect(() => hook.setProfile('no-such-profile')).toThrow(/Unknown profile/);
  });
});

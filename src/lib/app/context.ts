// The service aggregate the runtime harness sees as `window.__gedit.ctx` (plan §7.9, AD-3).
// Written by the preludes; each one adds the singletons its milestone introduces.
//
// This is NOT a service locator: features import the modules they need directly, so that
// the dependency graph stays readable and tree-shakeable. `ctx` exists so that a scenario
// can drive the app without going through the DOM, and so that `+page` has one thing to
// hand to `installTestHook`.
//
// Because it imports every singleton, anything imported here is evaluated as soon as the
// app boots. `monaco/editorService.ts` must therefore keep `$lib/monaco/core` behind a
// dynamic import (see `monaco/core.ts`), or Monaco would land in the initial bundle and
// run during prerender.

import { commands } from '$lib/app/registry/commands';
import { panels } from '$lib/app/registry/panels';
import { ribbon } from '$lib/app/registry/ribbon';
import { statusItems } from '$lib/app/registry/statusItems';
import { calculator } from '$lib/app/calculator';
import { calculatorCards } from '$lib/app/calculatorCards';
import { calculatorContext } from '$lib/app/calculatorContext';
import { calculatorLink } from '$lib/app/calculatorLink';
import { compare } from '$lib/app/compare';
import { dialogs } from '$lib/app/dialogs';
import { external } from '$lib/app/external';
import { files } from '$lib/app/fileOps';
import { modal } from '$lib/app/modalService';
import { modals } from '$lib/app/modals';
import { outline } from '$lib/app/outlineService';
import { print } from '$lib/app/print';
import { recovery } from '$lib/app/recovery';
import { scripts } from '$lib/app/scripts';
import { session } from '$lib/app/session';
import { status } from '$lib/app/status';
import { templates } from '$lib/app/templateService';
import { transforms } from '$lib/app/transforms';
import { userKeys } from '$lib/app/keys/userKeys';
import { userConfig } from '$lib/app/userConfig';
import { bookmarks } from '$lib/monaco/bookmarks';
import { channelPanes } from '$lib/monaco/channelPanes';
import { editor } from '$lib/monaco/editorService';
import { channels } from '$lib/stores/channels';
import { codes } from '$lib/stores/codes';
import { docs } from '$lib/stores/documents';
import { fileMemory } from '$lib/stores/fileMemory';
import { layout } from '$lib/stores/layout';
import { machines } from '$lib/stores/machines';
import { materials } from '$lib/stores/materials';
import { pages } from '$lib/stores/pages';
import { profiles } from '$lib/stores/profiles';
import { recent } from '$lib/stores/recent';
import { results } from '$lib/stores/results';
import { settings } from '$lib/stores/settings';
import { uiState } from '$lib/stores/uiState';
import { t } from '$lib/i18n';
import type { AppContext } from '$lib/app/types';

export const ctx: AppContext = {
  commands,
  ribbon,
  panels,
  statusItems,
  docs,
  editor,
  files,
  dialogs,
  modals,
  status,
  layout,
  profiles,
  t,
  settings,
  uiState,
  recent,
  external,
  compare,
  codes,
  outline,
  transforms,
  results,
  bookmarks,
  scripts,
  machines,
  fileMemory,
  session,
  recovery,
  channels,
  userConfig,
  modal,
  templates,
  channelPanes,
  print,
  userKeys,
  packages: userConfig.packages,
  pages,
  calculator,
  calculatorCards,
  calculatorLink,
  calculatorContext,
  materials,
};

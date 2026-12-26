// The crate context of a document (plan §7.5, AD-13, AD-31): the one place that puts the
// effective view of a document, its machine blocks and its channel set into `buildContext`.
// A script run (`app/scripts.ts`) and the Backplot (`app/backplot.ts`) both call `build`, each
// with its own scope, caret and parameters; a new member of the context is added here once.
//
// `createDocumentContext(deps)` (AD-2), so a unit test drives it with a fake machine lookup and
// a fake channel service.

import { limitsBlock, motionBlock } from '$lib/core/machines/motion';
import { buildContext } from '$lib/core/scripting/context';
import type { ChannelService, DocMeta, MachineService } from '$lib/app/types';
import type { EffectiveProfile, MachineLimits, MachineMotion } from '$lib/core/machines/types';
import type { ScriptContextInput, ScriptContextV2 } from '$lib/core/scripting/types';

/** The valid motion and limits blocks of a machine; a missing or broken block is absent. */
export interface MachineBlocks {
  motion?: MachineMotion;
  limits?: MachineLimits;
}

export interface DocumentContextDeps {
  machines: Pick<MachineService, 'get'>;
  /** Optional so a fake that predates M12 still builds; without it no context has channels. */
  channels?: Pick<ChannelService, 'fresh'>;
}

/** What the caller decides; everything else comes from the document's effective view. */
export interface DocumentContextRequest {
  doc: DocMeta;
  /** `machines.effective(doc.id)`; the caller has it already and reports its own failure. */
  effective: EffectiveProfile;
  input: ScriptContextInput;
  /** Send every line around a selection, however many. */
  uncapped?: boolean;
  cursor: { line: number; column: number };
  params: Record<string, unknown>;
  /** The blocks the caller read earlier (a form prefilled from them); read here when absent. */
  blocks?: MachineBlocks;
}

export interface DocumentContext {
  /** The valid motion and limits blocks of the document's machine, for the context and the prefill. */
  blocksOf(effective: EffectiveProfile): MachineBlocks;
  build(request: DocumentContextRequest): ScriptContextV2;
}

export function createDocumentContext(deps: DocumentContextDeps): DocumentContext {
  /** A broken or missing block gives nothing, and the run goes on without it. */
  function blocksOf(effective: EffectiveProfile): MachineBlocks {
    const id = effective.machine.id;
    const record = id === null ? undefined : deps.machines.get(id);
    if (record === undefined) return {};
    const sets = { axes: effective.profile.addresses?.axes ?? [], angular: effective.profile.addresses?.angular ?? [] };
    const motion = motionBlock(record, 'machine', sets);
    const limits = limitsBlock(record, 'machine', sets);
    return {
      ...(motion.state === 'valid' ? { motion: motion.motion } : {}),
      ...(limits.state === 'valid' ? { limits: limits.limits } : {}),
    };
  }

  /** The channel set of the document, or nothing when there is none or it cannot be had. */
  function channelSetOf(doc: DocMeta) {
    try {
      const set = deps.channels?.fresh(doc.id);
      return set !== undefined && set.layout !== 'none' ? set : undefined;
    } catch {
      return undefined;
    }
  }

  function build(request: DocumentContextRequest): ScriptContextV2 {
    const { doc, effective } = request;
    return buildContext({
      doc,
      profile: effective.profile,
      codes: effective.codes.codes,
      machine: effective.machine,
      channels: channelSetOf(doc),
      ...(request.blocks ?? blocksOf(effective)),
      input: request.input,
      uncapped: request.uncapped,
      cursor: request.cursor,
      params: request.params,
    });
  }

  return { blocksOf, build };
}

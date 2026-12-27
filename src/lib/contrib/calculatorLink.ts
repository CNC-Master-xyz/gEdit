// Between the program and the calculator: Send Selection (also in the editor's right-click menu),
// Insert Result, Replace with Result, Calculate Selection and Use State at Cursor
// (docs/planning/calculator.md). One feature per file (plan AD-3); see ./README.md.
// Owner: Program link. The work is in `app/calculatorLink.ts`.
// The commands are on while a document is open; what is missing (a selection, a result, a card) is
// said by the service, in words.

import Crosshair from 'lucide-svelte/icons/crosshair';
import Equal from 'lucide-svelte/icons/equal';
import Replace from 'lucide-svelte/icons/replace';
import Send from 'lucide-svelte/icons/send';
import TextCursorInput from 'lucide-svelte/icons/text-cursor-input';
import { calculatorLink } from '$lib/app/calculatorLink';
import { asIcon } from '$lib/app/icons';
import type { CommandContext, Contribution } from '$lib/app/types';

const documentOpen = (c: CommandContext): boolean => c.activeDocId !== null;

export default {
  id: 'calculatorLink',
  commands: [
    {
      id: 'calculator.sendSelection',
      title: 'calculatorLink.command.sendSelection',
      category: 'calculator.category',
      icon: asIcon(Send),
      // After Monaco's own Cut, Copy and Paste group ('9_cutcopypaste').
      contextMenu: { group: '9_gedit_calculator', order: 1 },
      enabled: documentOpen,
      run: () => void calculatorLink.sendSelection(),
    },
    {
      id: 'calculator.insertResult',
      title: 'calculatorLink.command.insertResult',
      category: 'calculator.category',
      icon: asIcon(TextCursorInput),
      enabled: documentOpen,
      run: () => void calculatorLink.insert(),
    },
    {
      id: 'calculator.replaceSelection',
      title: 'calculatorLink.command.replaceSelection',
      category: 'calculator.category',
      icon: asIcon(Replace),
      enabled: documentOpen,
      run: () => void calculatorLink.replace(),
    },
    {
      id: 'calculator.calculateSelection',
      title: 'calculatorLink.command.calculateSelection',
      category: 'calculator.category',
      icon: asIcon(Equal),
      enabled: documentOpen,
      run: () => void calculatorLink.calculateSelection(),
    },
    {
      id: 'calculator.useState',
      title: 'calculatorLink.command.useState',
      category: 'calculator.category',
      icon: asIcon(Crosshair),
      enabled: documentOpen,
      run: () => void calculatorLink.useState(),
    },
  ],
  // Tools tab, group Calculator: between Calculator (50) and Clear Tape (56) of `calculator.ts`.
  ribbon: [
    { tab: 'tools', group: 'calculator.group', command: 'calculator.sendSelection', order: 51 },
    { tab: 'tools', group: 'calculator.group', command: 'calculator.insertResult', order: 52 },
    { tab: 'tools', group: 'calculator.group', command: 'calculator.replaceSelection', order: 53 },
    { tab: 'tools', group: 'calculator.group', command: 'calculator.calculateSelection', order: 54 },
    { tab: 'tools', group: 'calculator.group', command: 'calculator.useState', order: 55 },
  ],
} satisfies Contribution;

import { describe, expect, it } from 'vitest';
import { DEFAULT_LABELS } from '../types/defaultLabels.js';
import { deliveredNote } from './DeliveryInbox.js';
import { appliedNote } from './ServerLinkBox.js';

// The note a save to the server proposes: the deliveries of the inbox and
// the suggestions applied since the last one.

describe('the note a save proposes', () => {
  it('names each delivery applied, and nothing when there is none', () => {
    expect(deliveredNote(DEFAULT_LABELS.serverInboxNote, ['e_1', 'e_2'])).toBe('Delivery e_1 applied; Delivery e_2 applied');
    expect(deliveredNote(DEFAULT_LABELS.serverInboxNote, undefined)).toBe('');
  });

  it('names the suggestions applied', () => {
    expect(appliedNote(DEFAULT_LABELS.serverAppliedNote, ['s_1', 's_2'])).toBe('Applied: s_1, s_2');
    expect(appliedNote(DEFAULT_LABELS.serverAppliedNote, [])).toBe('');
  });
});

/* Restoring a preset's original brings back its design too (#1782): the
   general settings the reader gave it go with the drafts. */
import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('react', () => ({ useRef: <T>(v: T) => ({ current: v }) }));
vi.mock('../../storage/persistence.js', () => ({ savePresetGeneral: vi.fn() }));
vi.mock('../../storage/presetDrafts.js', () => ({
  getPresetDraft: vi.fn(),
  deletePresetDraft: vi.fn(async () => undefined),
  presetDraftKey: (id: string, locale?: string) => `${id}:${locale ?? ''}`,
}));

import { savePresetGeneral } from '../../storage/persistence.js';
import { deletePresetDraft } from '../../storage/presetDrafts.js';
import { usePresetOpening, type UsePresetOpeningDeps } from './presetOpening.js';

const ref = <T,>(current: T) => ({ current }) as React.RefObject<T>;

function useOpening(onScreen: { presetId: string; locale: string } | null) {
  const order: string[] = [];
  vi.mocked(savePresetGeneral).mockImplementation(() => void order.push('general'));
  const runPreset = vi.fn(async () => { order.push('run'); return true; });
  const discard = vi.fn(() => void order.push('discard'));
  const provider = { summary: { id: 'guide', name: 'Guide' } };
  const deps = {
    hashBundlesRef: ref(undefined),
    dispatch: vi.fn(),
    presetProvidersRef: ref([provider]),
    builtinPresetRef: ref(provider),
    liveDraftKeyRef: ref<string | null>('guide:es'),
    draftsRef: ref([{ key: 'guide:es', presetId: 'guide', locale: 'es' }, { key: 'guide:en', presetId: 'guide', locale: 'en' }]),
    removeDraftSummary: vi.fn(),
    switchBookRef: ref(<T,>(fn: () => Promise<T>) => fn()),
    applyDraft: vi.fn(),
    runPresetRef: ref(runPreset),
    late: {
      stateRef: ref({
        activeProjectId: null,
        activePresetId: onScreen?.presetId ?? 'other',
        presetApplied: onScreen,
      }),
      saverRef: ref({ discard }),
    },
  } as unknown as UsePresetOpeningDeps;
  return { opening: usePresetOpening(deps), runPreset, order };
}

describe('restorePresetOriginal (#1782)', () => {
  beforeEach(() => { vi.clearAllMocks(); });

  it('drops the general settings with the edition when asked, after the pending edits', async () => {
    const { opening, runPreset, order } = useOpening({ presetId: 'guide', locale: 'es' });
    await opening.restorePresetOriginalRef.current('guide', 'es', { general: true });
    expect(savePresetGeneral).toHaveBeenCalledWith('guide', null);
    expect(deletePresetDraft).toHaveBeenCalledWith('guide:es');
    expect(deletePresetDraft).not.toHaveBeenCalledWith('guide:en');
    expect(runPreset).toHaveBeenCalledWith(expect.anything(), 'all', 'es', { discardKey: 'guide:es' });
    expect(order).toEqual(['discard', 'general', 'run']);
  });

  it('keeps the general settings when one edition goes back alone', async () => {
    const { opening } = useOpening({ presetId: 'guide', locale: 'es' });
    await opening.restorePresetOriginalRef.current('guide', 'es');
    expect(savePresetGeneral).not.toHaveBeenCalled();
  });

  it('drops them when every edition goes back, the preset off screen', async () => {
    const { opening, runPreset } = useOpening(null);
    await opening.restorePresetOriginalRef.current('guide');
    expect(savePresetGeneral).toHaveBeenCalledWith('guide', null);
    expect(deletePresetDraft).toHaveBeenCalledTimes(2);
    expect(runPreset).not.toHaveBeenCalled();
  });
});

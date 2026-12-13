'use client';

// The browser's speech synthesis (#1978): a formula's spoken reading said
// aloud in its language, stopped when asked or when the panel goes.

import { useCallback, useEffect, useState, useSyncExternalStore } from 'react';
import { hasWindow } from '../../../../env/window.js';

interface Synth {
  speak(u: unknown): void;
  cancel(): void;
}

const synth = (): Synth | null => (hasWindow() ? ((window as unknown as { speechSynthesis?: Synth }).speechSynthesis ?? null) : null);
const Utterance = (): (new (text: string) => { lang: string; onend: (() => void) | null; onerror: (() => void) | null }) | null =>
  hasWindow() ? ((window as unknown as { SpeechSynthesisUtterance?: never }).SpeechSynthesisUtterance ?? null) : null;

const noSubscribe = () => () => {};
const canSpeak = (): boolean => synth() !== null && Utterance() !== null;

export function useSpeak(): { supported: boolean; speaking: boolean; speak: (text: string, lang: string) => void; stop: () => void } {
  // Known on the page only: the server renders it unsupported.
  const supported = useSyncExternalStore(noSubscribe, canSpeak, () => false);
  const [speaking, setSpeaking] = useState(false);

  const stop = useCallback(() => {
    synth()?.cancel();
    setSpeaking(false);
  }, []);

  const speak = useCallback((text: string, lang: string) => {
    const s = synth();
    const U = Utterance();
    if (!s || !U) return;
    s.cancel();
    const u = new U(text);
    u.lang = lang;
    u.onend = () => setSpeaking(false);
    u.onerror = () => setSpeaking(false);
    setSpeaking(true);
    s.speak(u);
  }, []);

  useEffect(() => () => synth()?.cancel(), []);

  return { supported, speaking, speak, stop };
}

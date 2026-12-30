// A public dictionary query and a standalone paragraph can use different
// sessions. Apply the same active dictionary settings to either session.
import type { NativeSession } from '../session/index.js';
import { activeLimits } from './limits.js';
import { normalizedRules, type HyphenationRules } from './ruleOptions.js';

type Rules = { key: string; settings: HyphenationRules };
const interned = new Map<string, Rules>();
let serial = 0;
let active: Rules | undefined;

export function setHyphenationRules(rules?: HyphenationRules): void {
  const settings = normalizedRules(rules);
  if (!settings) {
    active = undefined;
    return;
  }
  const key = JSON.stringify(settings);
  active = interned.get(key);
  if (!active) {
    if (interned.size >= 256) interned.clear();
    active = { key: `r${++serial}`, settings };
    interned.set(key, active);
  }
}

export function getHyphenationRulesKey(): string {
  return active?.key ?? '';
}

const sent = new WeakMap<NativeSession, { rules: Rules | undefined; limits: number }>();

export function configureLanguage(session: NativeSession, current = activeLimits()): void {
  const held = sent.get(session);
  if (!held || held.rules !== active || held.limits !== current.id) {
    session.setHyphenationRules({ ...active?.settings, limits: current.limits });
    sent.set(session, { rules: active, limits: current.id });
  }
}

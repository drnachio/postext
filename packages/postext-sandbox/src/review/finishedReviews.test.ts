import { describe, expect, it } from 'vitest';
import type { FinishedReview, Suggestion } from '../server/client.js';
import { lastNoticeByPerson, myLastNotice, openCountText, openSuggestionsOf, suggestedAfter } from './finishedReviews.js';

// The finished-review notices as the proofreader's screen and the editor
// in charge read them.

const notice = (id: string, who: string, revision: number, fecha: string, abiertas = 0): FinishedReview => ({
  id, fecha, por: { id: who, nombre: who.toUpperCase() }, papel: 'correccion', revision, sugerencias: { abiertas, total: abiertas }, nota: '',
});

const suggestion = (id: string, who: string, creada: string, estado: Suggestion['estado'] = 'abierta'): Suggestion => ({
  id, capitulo: 'chapters/01.md', revision: 3, ancla: { inicio: 0, fin: 1, antes: '', texto: 'a', despues: '' },
  tipo: 'comentario', nuevo: '', comentario: 'x', estado, autor: { id: who, nombre: who }, creada, decision: null,
});

const notices = [
  notice('t_3', 'ana', 4, '2026-11-26T12:00:00Z'),
  notice('t_2', 'ana', 3, '2026-11-26T10:40:00Z', 4),
  notice('t_4', 'eva', 3, '2026-11-26T11:00:00Z', 1),
  notice('t_1', 'ana', 3, '2026-11-25T09:00:00Z', 7),
];

describe('finished-review notices', () => {
  it('finds the last notice of the account on the revision open', () => {
    expect(myLastNotice(notices, 'ana', 3)?.id).toBe('t_2');
    expect(myLastNotice(notices, 'ana', 4)?.id).toBe('t_3');
    expect(myLastNotice(notices, 'eva', 4)).toBeNull();
    expect(myLastNotice(notices, null, 3)).toBeNull();
  });

  it('keeps the last notice of each person on a revision, the newest first', () => {
    expect(lastNoticeByPerson(notices, 3).map((n) => n.id)).toEqual(['t_4', 't_2']);
    expect(lastNoticeByPerson(notices, 5)).toEqual([]);
  });

  it('counts one\'s open suggestions and sees those made after the notice', () => {
    const list = [
      suggestion('s_1', 'ana', '2026-11-26T10:00:00Z'),
      suggestion('s_2', 'ana', '2026-11-26T10:30:00Z', 'aceptada'),
      suggestion('s_3', 'eva', '2026-11-26T11:30:00Z'),
    ];
    expect(openSuggestionsOf(list, 'ana')).toBe(1);
    const mine = myLastNotice(notices, 'ana', 3);
    expect(suggestedAfter(list, 'ana', mine)).toBe(false);
    expect(suggestedAfter([...list, suggestion('s_4', 'ana', '2026-11-26T10:41:00Z', 'retirada')], 'ana', mine)).toBe(false);
    expect(suggestedAfter([...list, suggestion('s_5', 'ana', '2026-11-26T10:41:00Z')], 'ana', mine)).toBe(true);
    expect(suggestedAfter(list, 'ana', null)).toBe(false);
  });

  it('says the count in words, one apart', () => {
    expect(openCountText('1 suggestion open', '__count__ suggestions open', 1)).toBe('1 suggestion open');
    expect(openCountText('1 suggestion open', '__count__ suggestions open', 0)).toBe('0 suggestions open');
    expect(openCountText('1 suggestion open', '__count__ suggestions open', 4)).toBe('4 suggestions open');
  });
});

import { describe, expect, it } from 'vitest';
import { putBackNotice, togetherLabel, togetherRequest } from './putBack';

const task = (payload: Record<string, unknown>) => ({ task_type: 'job_review', payload });

describe('putBack', () => {
  it('says nothing for a task whose run kept to its request', () => {
    expect(putBackNotice(task({ law_id: 'wet', article: '4' }))).toBeNull();
    expect(putBackNotice(task({ law_id: 'wet', article: '4', put_back: [] }))).toBeNull();
    expect(togetherRequest(task({ law_id: 'wet', article: '4' }))).toBeNull();
  });

  it('names the entries that were put back', () => {
    expect(putBackNotice(task({ article: '4', put_back: ['3'] }))?.text).toBe(
      'De verrijking wilde ook artikel 3 wijzigen',
    );
    expect(putBackNotice(task({ article: '4', put_back: ['3', '5', '7'] }))?.text).toBe(
      'De verrijking wilde ook artikelen 3, 5 en 7 wijzigen',
    );
  });

  it('only says a proposal was kept for the entries the server kept one for', () => {
    const none = putBackNotice(task({ article: '4', put_back: ['3', '5'] }));
    expect(none?.supportingText).toBe('Dat viel buiten de aanvraag en is teruggezet.');
    const one = putBackNotice(task({ article: '4', put_back: ['3', '5'], put_back_kept: ['5'] }));
    expect(one?.supportingText).toContain('Het voorstel voor artikel 5 is bewaard');
  });

  it('asks for the task article and the entries put back, each once', () => {
    const articles = togetherRequest(task({ article: 4, put_back: ['3', '4', '5'] }));
    expect(articles).toEqual(['4', '3', '5']);
    expect(togetherLabel(articles ?? [])).toBe('Verrijk artikelen 4, 3 en 5 samen');
  });

  it('offers no request for a whole regelwerk or for more than one request takes', () => {
    expect(togetherRequest(task({ put_back: ['3'] }))).toBeNull();
    const many = Array.from({ length: 15 }, (_, i) => String(i + 10));
    expect(togetherRequest(task({ article: '4', put_back: many }))).toBeNull();
  });
});

import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import MachineEmptyState from './MachineEmptyState.vue';

// Het knoplabel draagt twee dingen die alleen in de tekst zichtbaar zijn en die
// een volgende bewerking dus stilzwijgend kan platslaan:
//
//  1. het bereik - waar de knop het venster opent, kies je daar tussen dit
//     artikel en het hele regelwerk, dus het label mag geen van beide beloven;
//  2. de vorm - gebiedende wijs waar de klik hier iets doet, heel werkwoord
//     waar hij je eerst ergens heen brengt (login of traject).
//
// Geen enkele andere test raakt deze strings, terwijl de knop in vier panes
// staat (Machine en YAML, in de editor en in de Bibliotheek).

function mountEmpty(needs = '') {
  return mount(MachineEmptyState, {
    props: { canEnrich: true, needs },
  });
}

function enrichLabel(wrapper: ReturnType<typeof mountEmpty>) {
  return wrapper.find('[data-testid="enrich-btn"]').attributes('text');
}

describe('MachineEmptyState', () => {
  it('belooft geen bereik waar de knop het keuzevenster opent', () => {
    const label = enrichLabel(mountEmpty(''));
    expect(label).toBe('Verrijken');
  });

  it.each(['login', 'traject'])('gebruikt het hele werkwoord waar de knop routeert (%s)', (needs) => {
    const label = enrichLabel(mountEmpty(needs));
    expect(label).toBe('Dit regelwerk verrijken');
    expect(label).not.toMatch(/artikel/i);
  });

  it('noemt in de ondersteunende tekst beide keuzes', () => {
    const supporting = mountEmpty('')
      .find('[data-testid="no-machine-readable"]')
      .attributes('supporting-text');
    expect(supporting).toContain('dit artikel');
    expect(supporting).toContain('het hele regelwerk');
  });

  it('asks the view to start, and makes no choice of model itself', async () => {
    const w = mountEmpty('');
    expect(w.find('nldd-split-button').exists()).toBe(false);
    await w.find('[data-testid="enrich-btn"]').trigger('click');
    expect(w.emitted('enrich')).toHaveLength(1);
  });
  describe('with a proposal ready for another article', () => {
    function mountReview(props: Record<string, unknown>) {
      return mount(MachineEmptyState, {
        props: { canEnrich: true, reviewReady: true, reviewArticle: '3', ...props },
      });
    }

    it('offers to enrich this article beside reviewing that one', async () => {
      const w = mountReview({ reviewElsewhere: true });
      expect(w.find('[data-testid="review-btn"]').exists()).toBe(true);
      await w.find('[data-testid="enrich-btn"]').trigger('click');
      expect(w.emitted('enrich')).toHaveLength(1);
    });

    it('offers only the review when the proposal is about this article', () => {
      const w = mountReview({ reviewElsewhere: false });
      expect(w.find('[data-testid="enrich-btn"]').exists()).toBe(false);
    });

    it('offers no second run while this article is being enriched, and says one runs', () => {
      const w = mountReview({ reviewElsewhere: true, enriching: true });
      expect(w.find('[data-testid="enrich-btn"]').exists()).toBe(false);
      expect(w.find('[data-testid="review-ready"]').attributes('supporting-text')).toContain(
        'Voor dit artikel maken we ook een voorstel.',
      );
    });
  });
});

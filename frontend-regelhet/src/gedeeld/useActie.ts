// What a screen keeps for an action it sends to the server: whether it is
// under way (`bezig`), why it failed (`fout`, for the screen to show), and
// the idempotency key that makes sending it twice harmless.
import { ref } from 'vue';
import { foutTekst, nieuweSleutel } from './http';

export function useActie() {
  const bezig = ref(false);
  const fout = ref('');
  let sleutel = nieuweSleutel();

  /**
   * Sends `actie` with the current key, `bezig` while it runs, then does
   * `daarna` with its answer. The key changes only once `actie` succeeds: a
   * retry after a failure sends the same one, so the server answers it once.
   * A failure of either goes to `fout`. The answer is whether both succeeded.
   */
  async function voer<T>(actie: (sleutel: string) => Promise<T>, daarna?: (antwoord: T) => unknown): Promise<boolean> {
    bezig.value = true;
    fout.value = '';
    try {
      const antwoord = await actie(sleutel);
      sleutel = nieuweSleutel();
      await daarna?.(antwoord);
      return true;
    } catch (e) {
      fout.value = foutTekst(e);
      return false;
    } finally {
      bezig.value = false;
    }
  }

  /** A new key, for a form that starts over. */
  const nieuweActie = () => {
    sleutel = nieuweSleutel();
  };

  return { bezig, fout, voer, nieuweActie };
}

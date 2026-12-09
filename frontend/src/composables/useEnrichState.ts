/**
 * useEnrichState - de verrijk-/beoordeel-staat van één wet, zoals de lege
 * Machine- en YAML-panes die tonen: loopt er een verrijking, staat er een
 * voorstel klaar, en waar moet je heen als je erop klikt.
 *
 * Bestaat omdat Bibliotheek en Editor allebei dezelfde wet in dezelfde panes
 * tonen en dus hetzelfde moeten melden. Die blokken stonden regel-voor-regel
 * dubbel en liepen uit elkaar: de ene helft kreeg wél een refresh van de
 * gedeelde takenlijst en de andere niet, waardoor de editor bij een deeplink
 * "Verrijk deze wet" aanbood terwijl er al een voorstel klaarlag.
 *
 * Bewust op useTaskActions gebouwd en niet op useTasks: dit is de niet-pollende
 * helft. Een view die een wet toont mag de 30s-poll van de takenlijst niet
 * ongevraagd starten (die draait ook voor anonieme bezoekers), dus verversen we
 * gericht: één keer bij mount, na elke eigen verrijk-aanvraag, en zolang je naar
 * de bezig-staat kijkt (usePollWhile).
 */
import { computed, onMounted, toValue, type MaybeRefOrGetter } from 'vue';
import { useRouter } from 'vue-router';
import { useAuth } from './useAuth';
import { useTaskActions, usePollWhile } from './useTasks';
import { reviewTarget, sameTraject } from '../lib/taskReview';
import { runTouchesArticle } from '../lib/enrichScope';
import type { Task } from '../lib/taskCategories';
import type { LawReaders } from '../lib/lawReaders';
import { apiFetch } from '@regelrecht/frontend-shared';

export interface EnrichStateSources {
  trajectRef: MaybeRefOrGetter<string | null | undefined>;
  lawId: MaybeRefOrGetter<string | null | undefined>;
  articleNumber: MaybeRefOrGetter<string | number | null | undefined>;
  reviewActive?: MaybeRefOrGetter<boolean | undefined>;
}

// Structural view of a running job (`RunningTaskJob`, owned by useTasks); only
// the fields read here.
interface RunningJobView {
  job_type?: string;
  law_id?: string | null;
  traject_ref?: string | null;
  articles?: string[] | null;
}

/**
 * @param {object} sources - refs/getters van de view.
 * @param {import('vue').Ref<string|null>} sources.trajectRef - actief traject.
 * @param {import('vue').Ref<string|null>} sources.lawId - de getoonde wet.
 * @param {import('vue').Ref<string|number|null>} sources.articleNumber - het geopende artikel.
 * @param {import('vue').Ref<boolean>} [sources.reviewActive] - beoordeel je die
 *   taak op dit moment al? Dan hoeft de pane 'er ligt een voorstel klaar' niet
 *   te melden. Alleen de editor kent die modus.
 */
export function useEnrichState({ trajectRef, lawId, articleNumber, reviewActive }: EnrichStateSources) {
  const router = useRouter();
  const { authenticated } = useAuth();
  const {
    refresh: refreshTasks,
    requestEnrich: requestEnrichRaw,
    running: runningJobs,
    tasks: openTasks,
  } = useTaskActions();

  // The enrichments of this law running in this traject.
  //
  // Matched on traject too: `running`, like the task list, is account-wide,
  // while the editor-api refuses a request per (law, traject). A run in
  // traject A would otherwise put the pane in traject B on "busy" and hide
  // the button there for a request that would be taken.
  const lawRuns = computed(() => {
    const traject = toValue(trajectRef);
    if (!traject) return [];
    return runningJobs.value.filter(
      (job: RunningJobView) =>
        job.job_type === 'enrich' &&
        job.law_id === toValue(lawId) &&
        sameTraject(job.traject_ref, traject),
    );
  });
  // Is a run busy with the open article? Then the empty pane says so instead
  // of offering the buttons again; a second request would meet a 409. Runs on
  // other articles of the law are not in the way: those go side by side
  // (`traject_enrich_overlap` in the pipeline), so the pane of another
  // article keeps its button. A run for the whole law touches every article.
  const isEnriching = computed(() =>
    lawRuns.value.some((job: RunningJobView) =>
      runTouchesArticle(job.articles, toValue(articleNumber)),
    ),
  );
  // Poll while any run of this law is going, not only one on the open
  // article: when a run elsewhere in the law finishes, its proposal shows up
  // in this pane as well. See usePollWhile. Placed after lawRuns and behind
  // the arguments of this composable: the watch reads its source at once to
  // set the dependency, so everything it touches has to exist already.
  usePollWhile(() => lawRuns.value.length > 0);

  // Staat er al een beoordeelbaar voorstel klaar voor deze wet? Eén verrijking
  // levert een taak per gewijzigd artikel, dus meestal staan er meerdere open
  // voor deze wet. Je kijkt naar één artikel, dus de taak van dát artikel gaat
  // voor; is die er niet, dan de eerste van de wet - beter naar een naburig
  // voorstel wijzen dan naar niets.
  //
  // Ook op traject matchen, niet alleen op wet: de takenlijst is account-breed
  // en dezelfde wet leeft in meerdere trajecten. Een open taak uit traject A
  // kaapte anders de pane in traject B - inclusief de "Beoordeel voorstel"-knop,
  // die dan naar A navigeert en de "Verrijk deze wet"-knop van B verdringt.
  // Zonder actief traject (globale corpus-weergave) matcht er dus niets: een
  // voorstel hoort bij een traject en valt daarbuiten niet te beoordelen.
  //
  // Vergelijken via sameTraject en niet op de hele string: de taak draagt de
  // ref van het aanvraagmoment, en het slug-deel daarvan verandert mee met de
  // naam van het traject. Na een hernoeming zou een letterlijke vergelijking
  // het eigen voorstel niet meer herkennen.
  const pendingReviewTask = computed(() => {
    const traject = toValue(trajectRef);
    if (!traject) return null;
    const forLaw: Task[] = openTasks.value.filter(
      (t: Task) =>
        t.task_type === 'job_review' &&
        t.payload?.law_id === toValue(lawId) &&
        sameTraject(t.payload?.traject_ref, traject),
    );
    if (!forLaw.length) return null;
    const here = String(toValue(articleNumber) ?? '');
    // forLaw is non-empty (checked above).
    return forLaw.find((t) => String(t.payload?.article ?? '') === here) ?? forLaw[0]!;
  });
  const reviewReady = computed(
    () => !!pendingReviewTask.value && !toValue(reviewActive),
  );
  const reviewArticleForPane = computed(() =>
    pendingReviewTask.value?.payload?.article == null
      ? ''
      : String(pendingReviewTask.value.payload.article),
  );
  // Is the proposal the pane points to about another article than the open
  // one? Then it does not stand in the way of enriching this article, and the
  // pane offers both. A proposal for the open article, or for the whole law,
  // is decided on first.
  const reviewElsewhere = computed(() => {
    const there = reviewArticleForPane.value;
    return !!there && there !== String(toValue(articleNumber) ?? '');
  });

  function openReviewForLaw() {
    const target = reviewTarget(pendingReviewTask.value);
    if (target) router.push(target);
  }

  // Naar de takenlijst, gefilterd op deze wet: daar staat de lopende aanvraag
  // als rij met activity-indicator.
  function openTasksForLaw() {
    const ref_ = toValue(trajectRef);
    const id = toValue(lawId);
    if (!ref_ || !id) return;
    router.push({
      name: 'taken-traject',
      params: { trajectRef: ref_, categorie: 'wet', contextLawId: id },
    });
  }

  // `running`/`tasks` worden alleen door een refresh gevuld; deze composable
  // pollt niet uit zichzelf. Eén keer bij mount is genoeg om na een herlaad of
  // een deeplink te weten wat er voor deze wet loopt of klaarstaat.
  onMounted(() => {
    if (authenticated.value) refreshTasks();
  });

  // Verrijken aanvragen mét de refresh erachteraan: zonder die refresh blijft
  // `isEnriching` false, slaat de bezig-staat niet om en begint usePollWhile
  // nooit te pollen. Die koppeling hoort hier en niet bij elke aanroeper - daar
  // is hij één keer vergeten.
  async function requestEnrich(provider?: string, articles?: string[], recipe?: string) {
    // Both callers (LibraryView, EditorView) only call this with a traject and
    // a law; nothing here checks that.
    const result = await requestEnrichRaw(
      toValue(trajectRef) as string,
      toValue(lawId) as string,
      provider,
      articles,
      recipe,
    );
    await refreshTasks();
    return result;
  }

  /**
   * Which articles in other laws of the traject read this regelwerk. Null
   * outside a traject and when the lookup fails: the enrich sheet shows the
   * readers as extra information, and a failure there must not stand in the
   * way of asking for an enrichment.
   */
  async function loadReaders(): Promise<LawReaders | null> {
    const traject = toValue(trajectRef);
    const law = toValue(lawId);
    if (!traject || !law) return null;
    try {
      const res = await apiFetch(
        `/api/trajects/${encodeURIComponent(traject)}/corpus/laws/${encodeURIComponent(law)}/consumers`,
      );
      const json = (await res.json()) as Partial<LawReaders> | null;
      if (!json || !Array.isArray(json.consumers)) return null;
      return { consumers: json.consumers, complete: json.complete === true };
    } catch {
      return null;
    }
  }

  return {
    loadReaders,
    isEnriching,
    pendingReviewTask,
    reviewReady,
    reviewArticleForPane,
    reviewElsewhere,
    openReviewForLaw,
    openTasksForLaw,
    requestEnrich,
    refreshTasks,
  };
}

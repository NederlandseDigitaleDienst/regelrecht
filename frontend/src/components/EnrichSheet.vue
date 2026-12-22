<script setup lang="ts">
/**
 * EnrichSheet - asking for an enrichment: what to enrich and with which model.
 *
 * One entry for every place that offers enrichment (the empty Machine and YAML
 * panes, the menu of a pane that already has a model, in the editor and in the
 * library). The choices used to hang on the button itself, as a split button
 * with a menu of models; a second choice, the reach, does not fit there.
 *
 * The sheet makes the request itself through `request`, which the view gets
 * from useEnrichState, and reports a refusal in place: closing first and
 * reporting on the page would take the choices away from the message about
 * them. On success it closes and emits `requested`.
 *
 * Opened with `show()` (nldd-sheet is imperative), the pattern of
 * InviteMembersSheet.
 */
import { computed, ref } from 'vue';
import type { NLDDSheet } from '@nldd/design-system/sheet';
import { ENRICH_PROVIDER_OPTIONS, providerChoiceLabel, providerOption } from '../lib/enrichProviders';
import { readerAction, readersOfArticle, type LawReader, type LawReaders } from '../lib/lawReaders';
import { articleLabel, articleReference, isAnnexNumber } from '../lib/articleLabel';

/** What the server said about a request that was not refused outright. */
interface EnrichOutcome {
  alreadyRunning: boolean;
  tooMany: boolean;
  /** The server's words for a 409: which run is in the way. */
  refusal?: string;
}

/** A recipe a request names; without one the model is written and checked. */
export type EnrichRecipe = 'verify';

/** What was asked for, for the view to report. */
export interface EnrichRequested {
  /** The article that was asked for; null for the whole regelwerk. */
  article: string | null;
}

const props = withDefaults(
  defineProps<{
    /** The open article. Without one only the whole regelwerk can be asked for. */
    articleNumber?: string | null;
    /** Sends the request: the provider (undefined for the default), the
     *  articles (undefined for the whole regelwerk) and the recipe (left out
     *  for writing the model). */
    request: (provider?: string, articles?: string[], recipe?: EnrichRecipe) => Promise<EnrichOutcome>;
    /** The `machine_readable` of the open article, to tell which readers of
     *  the regelwerk read this article. */
    articleModel?: unknown;
    /** Looks up which articles in other laws read the regelwerk; null when
     *  that is not known. Without it the sheet says nothing about readers. */
    loadReaders?: () => Promise<LawReaders | null>;
    /** The traject's own default provider; null when it follows the
     *  environment. Only used to say what "Standaard" runs on. */
    trajectProvider?: string | null;
  }>(),
  { articleNumber: null, articleModel: undefined, loadReaders: undefined, trajectProvider: null },
);

const emit = defineEmits<{
  requested: [what: EnrichRequested];
}>();

type Reach = 'article' | 'law';
/** What the run does: write the model, or only check the one that is there. */
type Recipe = 'translate' | EnrichRecipe;
/** The radio value that stands for "no provider named". */
const DEFAULT_PROVIDER = '';

const sheetEl = ref<NLDDSheet | null>(null);
const reach = ref<Reach>('law');
const provider = ref(DEFAULT_PROVIDER);
const recipe = ref<Recipe>('translate');
const busy = ref(false);
const error = ref('');
/** The article the sheet was opened for. Held here and not read off the prop
 *  at submit: the reader can move to another article behind an open sheet,
 *  and the request has to be for the article the sheet names. */
const article = ref<string | null>(null);

const hasArticle = computed(() => article.value !== null);

/** The readers of the regelwerk, as looked up when the sheet opened. */
const readers = ref<LawReaders | null>(null);
/** The model of the article the sheet was opened for, held like `article`. */
const model = ref<unknown>(undefined);
/** The most readers listed; the rest is counted. */
const MAX_READERS_SHOWN = 5;

const readersInReach = computed<LawReader[]>(() => {
  if (!readers.value) return [];
  return reach.value === 'article' && article.value
    ? readersOfArticle(readers.value.consumers, article.value, model.value)
    : readers.value.consumers;
});
const readersShown = computed(() => readersInReach.value.slice(0, MAX_READERS_SHOWN));
const readersHidden = computed(() => readersInReach.value.length - readersShown.value.length);
const readersTitle = computed(() =>
  reach.value === 'article' ? 'Artikelen elders die dit artikel lezen' : 'Artikelen elders die dit regelwerk lezen',
);
const readersNote = computed(() => {
  const partial = readers.value && !readers.value.complete
    ? ' Een deel van het traject kon niet worden gelezen, dus de lijst is mogelijk niet volledig.'
    : '';
  if (readersInReach.value.length === 0) {
    return partial
      ? `Er zijn geen lezers gevonden.${partial}`
      : '';
  }
  return `Deze artikelen rekenen op de namen die hier staan.${partial}`;
});

/** Looks the readers up for this opening; a slow answer for an earlier
 *  opening is dropped. */
let readersLookup = 0;
async function lookUpReaders(): Promise<void> {
  readers.value = null;
  if (!props.loadReaders) return;
  const lookup = ++readersLookup;
  const found = await props.loadReaders().catch(() => null);
  if (lookup === readersLookup) readers.value = found;
}
/** A check needs a model to check, and is offered for one article: the walk
 *  over a whole regelwerk is a translation. */
const canVerify = computed(() => reach.value === 'article' && model.value != null);
const recipeHelp = computed(() =>
  recipe.value === 'verify'
    ? 'Het model dat er staat wordt naast de wettekst gelegd. Je krijgt alleen een voorstel als er iets niet klopt.'
    : 'Het model wordt opnieuw geschreven vanuit de wettekst en daarna gecontroleerd.',
);
/** What "Standaard" runs on. A traject default the menu does not know is
 *  ignored by the server too, so it falls back to the environment here. */
const defaultProviderHelp = computed(() => {
  const option = providerOption(props.trajectProvider);
  return option
    ? `Standaard is het model van dit traject: ${providerChoiceLabel(option)}.`
    : 'Standaard is het model dat voor deze omgeving is ingesteld.';
});
const reachHelp = computed(() =>
  reach.value === 'article'
    ? 'Alleen dit artikel krijgt een voorstel. De rest van het regelwerk blijft zoals het is.'
    : 'Alle artikelen van deze versie worden verrijkt, de bijlagen nog niet. Je krijgt een voorstel per gewijzigd artikel.',
);

function show(): void {
  // A request that is still under way keeps the sheet as it is: resetting it
  // here would enable the button for a second request.
  if (!busy.value) {
    // An annex is not enriched yet, so there only the whole regelwerk is left.
    article.value = isAnnexNumber(props.articleNumber) ? null : props.articleNumber || null;
    model.value = props.articleModel;
    void lookUpReaders();
    // The smaller request is the default where there is one to make: it is
    // quicker, and a whole regelwerk is one choice away.
    reach.value = article.value ? 'article' : 'law';
    provider.value = DEFAULT_PROVIDER;
    recipe.value = 'translate';
    error.value = '';
  }
  sheetEl.value?.show?.();
}
function close(): void {
  sheetEl.value?.hide?.();
}

/** The value of a radio group's change event; only the field that got checked counts. */
function chosen(e: Event): string | null {
  const detail = (e as CustomEvent<{ checked?: boolean; value?: string } | null>).detail;
  return detail?.checked && typeof detail.value === 'string' ? detail.value : null;
}
function onReachChange(e: Event): void {
  const value = chosen(e);
  if (value === 'article' || value === 'law') reach.value = value;
}
function onRecipeChange(e: Event): void {
  const value = chosen(e);
  if (value === 'translate' || value === 'verify') recipe.value = value;
}
function onProviderChange(e: Event): void {
  const value = chosen(e);
  if (value !== null) provider.value = value;
}

async function submit(): Promise<void> {
  if (busy.value) return;
  const asked = reach.value === 'article' ? article.value : null;
  busy.value = true;
  error.value = '';
  try {
    // The choice is only on screen while a check is possible; a choice made
    // before the reach changed does not ride along.
    const verify = canVerify.value && recipe.value === 'verify';
    const { alreadyRunning, tooMany, refusal } = await props.request(
      provider.value || undefined,
      asked ? [asked] : undefined,
      ...(verify ? (['verify'] as const) : []),
    );
    if (alreadyRunning) {
      // The server names what is in the way (the whole regelwerk, or which
      // article), since runs on different articles do go side by side.
      error.value = refusal || 'Er loopt al een verrijking voor dit regelwerk. Wacht tot die klaar is.';
    } else if (tooMany) {
      error.value = 'Je hebt te veel verrijkingen tegelijk lopen. Wacht tot er een klaar is.';
    } else {
      emit('requested', { article: asked });
      close();
    }
  } catch {
    error.value = 'De verrijking kon niet worden aangevraagd. Probeer het opnieuw.';
  } finally {
    busy.value = false;
  }
}

defineExpose({ show });
</script>

<template>
  <!-- Teleported to body: a sheet left inside a split-view pane takes the
       height of that pane. Same reason as the other sheets. -->
  <Teleport to="body">
    <nldd-sheet ref="sheetEl" placement="right" width="480px" data-testid="enrich-sheet">
      <nldd-page sticky-header>
        <nldd-top-title-bar
          slot="header"
          text="Verrijken"
          heading-level="2"
          dismiss-text="Annuleer"
          collapse-anchor="verrijken-titel"
          @dismiss="close"
        ></nldd-top-title-bar>
        <nldd-simple-section width="full">
          <nldd-title id="verrijken-titel" slot="header" size="display-3" heading-level="2" text="Verrijken"></nldd-title>
          <nldd-form>
            <form novalidate @submit.prevent="submit">
              <nldd-form-field
                v-if="hasArticle"
                label="Wat wil je verrijken?"
              >
                <nldd-radio-button-group name="reach" @change="onReachChange">
                  <nldd-radio-button-field
                    value="article"
                    :label="articleLabel(article)"
                    :checked="reach === 'article' || undefined"
                  ></nldd-radio-button-field>
                  <nldd-radio-button-field
                    value="law"
                    label="Het hele regelwerk"
                    :checked="reach === 'law' || undefined"
                  ></nldd-radio-button-field>
                </nldd-radio-button-group>
                <nldd-text slot="help-text"><p>{{ reachHelp }}</p></nldd-text>
              </nldd-form-field>

              <nldd-inline-dialog
                v-if="!hasArticle"
                data-testid="enrich-sheet-annexes"
                text="Bijlagen worden nog niet verrijkt"
                supporting-text="Je krijgt voorstellen voor de artikelen van deze versie."
              ></nldd-inline-dialog>

              <nldd-form-field v-if="canVerify" label="Wat moet er gebeuren?">
                <nldd-radio-button-group name="recipe" @change="onRecipeChange">
                  <nldd-radio-button-field
                    value="translate"
                    label="Opnieuw verrijken"
                    :checked="recipe === 'translate' || undefined"
                  ></nldd-radio-button-field>
                  <nldd-radio-button-field
                    value="verify"
                    label="Alleen controleren"
                    :checked="recipe === 'verify' || undefined"
                  ></nldd-radio-button-field>
                </nldd-radio-button-group>
                <nldd-text slot="help-text"><p>{{ recipeHelp }}</p></nldd-text>
              </nldd-form-field>

              <nldd-form-section
                v-if="readers && (readersInReach.length > 0 || readersNote)"
                data-testid="enrich-sheet-readers-section"
              >
                <nldd-title slot="header" heading-level="3" :text="readersTitle" :supporting-text="readersNote || undefined"></nldd-title>
                <nldd-list v-if="readersShown.length > 0" appearance="box-tinted" data-testid="enrich-sheet-readers">
                  <nldd-list-item
                    v-for="reader in readersShown"
                    :key="`${reader.law_id}/${reader.article}/${reader.kind}/${reader.target}`"
                    size="md"
                  >
                    <nldd-text-cell
                      :text="`${reader.law_id}, ${articleReference(reader.article)}`"
                      :supporting-text="readerAction(reader)"
                    ></nldd-text-cell>
                  </nldd-list-item>
                  <nldd-list-item v-if="readersHidden > 0" size="md">
                    <nldd-text-cell :text="`En ${readersHidden} andere`"></nldd-text-cell>
                  </nldd-list-item>
                </nldd-list>
              </nldd-form-section>

              <nldd-form-field label="Taalmodel">
                <nldd-radio-button-group name="provider" @change="onProviderChange">
                  <nldd-radio-button-field
                    :value="DEFAULT_PROVIDER"
                    label="Standaard"
                    :checked="provider === DEFAULT_PROVIDER || undefined"
                  ></nldd-radio-button-field>
                  <nldd-radio-button-field
                    v-for="option in ENRICH_PROVIDER_OPTIONS"
                    :key="option.id"
                    :value="option.id"
                    :label="providerChoiceLabel(option)"
                    :checked="provider === option.id || undefined"
                  ></nldd-radio-button-field>
                </nldd-radio-button-group>
                <nldd-text slot="help-text" data-testid="enrich-sheet-provider-help"><p>{{ defaultProviderHelp }}</p></nldd-text>
              </nldd-form-field>

              <nldd-inline-dialog
                v-if="error"
                data-testid="enrich-sheet-error"
                variant="alert"
                text="De verrijking is niet gestart"
                :supporting-text="error"
              ></nldd-inline-dialog>

              <nldd-form-actions>
                <nldd-button-group width="full">
                  <nldd-button
                    appearance="primary"
                    size="md"
                    type="submit"
                    width="full"
                    data-testid="enrich-sheet-submit"
                    :text="busy ? 'Bezig…' : canVerify && recipe === 'verify' ? 'Start controle' : 'Start verrijking'"
                    :disabled="busy || undefined"
                  ></nldd-button>
                </nldd-button-group>
              </nldd-form-actions>
            </form>
          </nldd-form>
        </nldd-simple-section>
      </nldd-page>
    </nldd-sheet>
  </Teleport>
</template>

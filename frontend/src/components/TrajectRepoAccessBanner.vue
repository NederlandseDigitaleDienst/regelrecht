<script setup lang="ts">
/**
 * Warning for a traject member whose own GitHub account has no write access
 * to the traject's repository. Shown when the traject opens, before the
 * member edits anything: every save would fail until the account is added.
 *
 * It renders nothing for every other answer. `ok` and `not_applicable` need
 * no notice, `unknown` is not a refusal, and for `not_linked` the save itself
 * leads into the connect flow (the 428 that apiAuthGuard picks up).
 *
 * Not dismissible: it disappears when the account gets access.
 *
 * The root is the bar itself, so AppShell passes its slot name through.
 */
import { computed } from 'vue';
import { useTrajectRepoAccess } from '../composables/useTrajectRepoAccess';

const { refusal } = useTrajectRepoAccess();

const supportingText = computed(() => {
  const r = refusal.value;
  if (!r) return '';
  const account = r.githubLogin ? `Je GitHub-account ${r.githubLogin}` : 'Je gekoppelde GitHub-account';
  // The remedy is worded as the server words it when a save is refused
  // (ASK_FOR_WRITE_ACCESS in credentials.rs).
  return `${account} heeft geen schrijftoegang tot ${r.repo}. Vraag de eigenaar van het traject of een beheerder van de repository om dat account schrijftoegang te geven. Tot die tijd mislukt opslaan.`;
});
</script>

<template>
  <nldd-container v-if="refusal" padding="8" padding-top="0">
    <nldd-banner
      size="sm"
      variant="warning"
      data-testid="traject-repo-access-banner"
      text="Je kunt in dit traject nog niet opslaan"
      :supporting-text="supportingText"
    ></nldd-banner>
  </nldd-container>
</template>

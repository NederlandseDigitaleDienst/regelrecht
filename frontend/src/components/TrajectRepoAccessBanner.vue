<script setup lang="ts">
/**
 * Warning for a traject member whose own GitHub account has no write access
 * to the traject's repository. Nothing for `not_linked`: there the save
 * itself leads into the connect flow.
 */
import { computed } from 'vue';
import { useTrajectRepoAccess } from '../composables/useTrajectRepoAccess';

const { refusal } = useTrajectRepoAccess();

const supportingText = computed(() => {
  const r = refusal.value;
  if (!r) return '';
  const account = r.githubLogin ? `Je GitHub-account ${r.githubLogin}` : 'Je gekoppelde GitHub-account';
  // Keep in step with ASK_FOR_WRITE_ACCESS in credentials.rs.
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

// RR Regelwerk aan de winkel: a bestuurder establishes the regelwerken of their organisation
// by signing them, and anyone can then check that what is published is authentic.
//
// The store sets itself up before the app mounts: it creates the demo trust infrastructure
// and signs the regelwerken that are already published. That is real cryptography in the
// browser, so it takes a moment.
import '@nldd/design-system';
import '@nldd/design-system/styles';
import '@nldd/design-system/styles/rich-text';
import './base.css';
import './presentation/presentation.css';
import { createApp } from 'vue';
import { setUpStore } from './winkel/store.js';

const mountPoint = document.getElementById('app');
try {
  await setUpStore();
  const { default: App } = await import('./App.vue');
  createApp(App).mount(mountPoint);
} catch (e) {
  console.error(e);
  const notice = document.createElement('nldd-banner');
  notice.setAttribute('variant', 'critical');
  notice.setAttribute('text', 'De winkel kon niet worden opgezet');
  notice.setAttribute('supporting-text', String(e?.message ?? e));
  mountPoint.replaceChildren(notice);
}

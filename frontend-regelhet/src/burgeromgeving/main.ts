// The citizen's entry (burger.html): the citizen's screens on their own,
// with the session cookie of the login (vervoer/cookie.ts). Nothing here
// imports the back office; scheiding.test.ts holds that.
import '@nldd/design-system';
import '@nldd/design-system/styles';
import '@nldd/design-system/themes';
import { createApp } from 'vue';
import { useColorScheme } from '@regelrecht/frontend-shared';
import { gebruikSessie } from '../gedeeld/sessie';
import { laadUiterlijk } from '../gedeeld/uiterlijk';
import BurgerShell from './BurgerShell.vue';
import { VERVOER } from './injectie';
import { maakBurgerRouter } from './router';
import { vervoer } from './vervoer/cookie';

const router = maakBurgerRouter(vervoer);
gebruikSessie(vervoer.sessie((reden) => void router.push({ name: 'toegang', query: { reden } })));

useColorScheme();
void laadUiterlijk();
createApp(BurgerShell).provide(VERVOER, vervoer).use(router).mount('#app');

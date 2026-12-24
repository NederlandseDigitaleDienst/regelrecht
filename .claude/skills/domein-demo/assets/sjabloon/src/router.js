import { createRouter, createWebHistory } from 'vue-router';
import { REGELING } from './data/regeling.js';
import { laadValidatie, validatie } from './lib/validatie.js';

// De presentatie is geen tabblad: de pill links in de balk opent en sluit haar.
// De tabbladen zijn de plekken waar je tijdens het verhaal iets laat zien, in
// de volgorde van dat verhaal.
export const TABS = [
  { name: 'controle', path: '/controle', text: 'Controle', icon: 'check-mark-circle', component: () => import('./views/ControleView.vue') },
  { name: 'regelwerken', path: '/regelwerken/:wet?/:artikel?', to: '/regelwerken', text: 'Regelwerken', icon: 'books', component: () => import('./views/RegelwerkenView.vue') },
  { name: 'aanvragen', path: '/aanvragen', text: REGELING.tab, icon: 'building', component: () => import('./views/AanvraagView.vue') },
  { name: 'begrippen', path: '/begrippen', text: 'Begrippen', icon: 'tag', component: () => import('./views/BegrippenView.vue') },
  { name: 'scenarios', path: '/scenarios', text: "Scenario's", icon: 'check-list', achtergrond: true, component: () => import('./views/ScenariosView.vue') },
];

export default createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  routes: [
    // De eerste keer: eerst de controle. Is die afgerond, dan opent de presentatie.
    { path: '/', component: { render: () => null }, beforeEnter: async () => { await laadValidatie(); return validatie.afgerond ? '/presentatie' : '/controle'; } },
    { name: 'presentatie', path: '/presentatie', component: () => import('./views/PresentatieView.vue') },
    ...TABS.map(({ name, path, component }) => ({ name, path, component })),
  ],
  scrollBehavior: () => ({ top: 0 }),
});

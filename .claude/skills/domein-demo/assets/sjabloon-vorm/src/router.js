import { createRouter, createWebHistory } from 'vue-router';

// De presentatie is geen tabblad: de pill links in de balk opent en sluit haar.
// De tabbladen zijn de plekken waar je tijdens het verhaal iets laat zien, in
// de volgorde van dat verhaal. Voeg er alleen een toe als een dia ernaar wijst.
export const TABS = [
  { name: 'regelwerken', path: '/regelwerken', text: 'Regelwerken', icon: 'books', component: () => import('./views/RegelwerkenView.vue') },
  { name: 'uitvoeren', path: '/uitvoeren', text: '%%UITVOEREN%%', icon: 'building', component: () => import('./views/UitvoerenView.vue') },
  { name: 'begrippen', path: '/begrippen', text: 'Begrippen', icon: 'tag', component: () => import('./views/BegrippenView.vue') },
];

export default createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  routes: [
    { path: '/', redirect: '/presentatie' },
    { name: 'presentatie', path: '/presentatie', component: () => import('./views/PresentatieView.vue') },
    ...TABS.map(({ name, path, component }) => ({ name, path, component })),
  ],
  scrollBehavior: () => ({ top: 0 }),
});

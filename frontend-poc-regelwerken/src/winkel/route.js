// A small hash router. The store has four kinds of screen and no server, so an address
// like #/winkel/ommerkerk-kwijtschelding is enough and stays shareable.
import { reactive } from 'vue';

function read() {
  const path = window.location.hash.replace(/^#/, '') || '/winkel';
  const [, section = 'winkel', slug = null] = path.split('/');
  return { path, section, slug };
}

export const route = reactive(read());

window.addEventListener('hashchange', () => Object.assign(route, read()));

export function go(path) {
  window.location.hash = path;
}

export const sections = [
  { id: 'winkel', text: 'Winkel', icon: 'cart' },
  { id: 'vaststellen', text: 'Ter vaststelling', icon: 'checklist' },
  { id: 'log', text: 'Transparantielog', icon: 'history' },
];

// A small hash router. The app has a handful of screens and no server, so an address like
// #/testbaan/vlietdorp-hondenbelasting is enough and stays shareable. The sections follow
// the story: the test track, the keuring, the store, the public log.
import { reactive } from 'vue';

function read() {
  const path = window.location.hash.replace(/^#/, '') || '/testbaan';
  const [, section = 'testbaan', slug = null] = path.split('/');
  return { path, section, slug };
}

export const route = reactive(read());

window.addEventListener('hashchange', () => Object.assign(route, read()));

export function go(path) {
  window.location.hash = path;
}

export const sections = [
  { id: 'testbaan', text: 'Testbaan', icon: 'refresh' },
  { id: 'vaststellen', text: 'Keuring', icon: 'checklist' },
  { id: 'winkel', text: 'Winkel', icon: 'cart' },
  { id: 'log', text: 'Transparantielog', icon: 'history' },
  { id: 'verkenning', text: 'Verkenning', icon: 'explore' },
];

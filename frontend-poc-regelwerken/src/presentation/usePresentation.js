// The presentation, after the deck of the RegelRecht demo (frontend-demo/src/presentation):
// the slides are data (dias.yaml), a slide with a route opens that screen next to the deck
// and points at part of it, and the keyboard steers. Simplified for this poc: one language,
// no personas, and the app's own hash router.
import { computed, ref } from 'vue';
import * as yaml from 'js-yaml';
import source from './dias.yaml?raw';
import { go } from '../winkel/route.js';

const slides = yaml.load(source);
const active = ref(false);
const index = ref(0);
// Pending highlight timers, cleared on every slide change and on stop: a pulse that fires
// after the deck closed, or a removal timer from the previous slide, would be noise.
let timers = [];
function clearTimers() {
  timers.forEach(clearTimeout);
  timers = [];
}
function later(fn, ms) {
  timers.push(setTimeout(fn, ms));
}

const current = computed(() => slides[index.value] ?? null);
const total = computed(() => slides.length);
/** A slide without a route fills the screen; one with a route sits in a rail next to the app. */
const isFull = computed(() => !current.value?.route);

function applyLayout() {
  const root = document.documentElement;
  root.classList.toggle('rr-presenting', active.value);
  root.classList.toggle('rr-presenting-full', active.value && isFull.value);
}

/** Pulse what the presenter points at; a selector that finds nothing never breaks the talk. */
function highlight(selector) {
  try {
    const nodes = [...document.querySelectorAll(selector)];
    nodes.forEach((n) => n.classList.add('rr-present-pulse'));
    nodes[0]?.scrollIntoView?.({ behavior: 'smooth', block: 'center' });
    later(() => nodes.forEach((n) => n.classList.remove('rr-present-pulse')), 1400);
  } catch {
    // An invalid selector is a typo in dias.yaml, not a reason to stop presenting.
  }
}

function runSlide(i) {
  clearTimers();
  document.querySelectorAll('.rr-present-pulse').forEach((n) => n.classList.remove('rr-present-pulse'));
  index.value = Math.max(0, Math.min(i, slides.length - 1));
  const s = current.value;
  if (s?.route) go(s.route);
  applyLayout();
  // The screen renders after the route changes; wait a moment before pointing at it.
  if (s?.highlight) later(() => highlight(s.highlight), 450);
}

function next() {
  if (index.value < slides.length - 1) runSlide(index.value + 1);
}
function prev() {
  if (index.value > 0) runSlide(index.value - 1);
}

function inField(e) {
  const path = e.composedPath?.() ?? [];
  return path.some((n) => n?.matches?.('input, textarea, select, [contenteditable]'));
}
function onButton(e) {
  const path = e.composedPath?.() ?? [];
  return path.some((n) => n?.matches?.('button, [role="button"], a[href], summary'));
}

/** Whether a sheet or dialog is open anywhere: it takes Escape, even when focus is on body. */
function overlayOpen() {
  if (document.querySelector('nldd-sheet[open], nldd-dialog[open], dialog[open]')) return true;
  try {
    return !!document.querySelector(':popover-open');
  } catch {
    return false;
  }
}

/** A key with Cmd, Ctrl or Alt belongs to the browser (find, back, private window), not the deck. */
function modified(e) {
  return e.metaKey || e.ctrlKey || e.altKey;
}

function onKey(e) {
  if (!active.value || inField(e) || modified(e)) return;
  if (e.key === 'Escape') {
    const path = e.composedPath?.() ?? [];
    if (overlayOpen() || path.some((n) => n?.matches?.('dialog[open], [popover]'))) return;
    stop();
    return;
  }
  // Space also presses the focused button; it must not do both.
  if (e.key === ' ' && onButton(e)) return;
  switch (e.key) {
    case 'ArrowRight':
    case ' ':
    case 'PageDown':
      e.preventDefault();
      next();
      break;
    case 'ArrowLeft':
    case 'PageUp':
      e.preventDefault();
      prev();
      break;
    case 'Home':
      runSlide(0);
      break;
    case 'End':
      runSlide(slides.length - 1);
      break;
    case 'f':
      if (document.fullscreenElement) document.exitFullscreen?.();
      else document.documentElement.requestFullscreen?.();
      break;
    default:
  }
}

function start(i = 0) {
  active.value = true;
  window.addEventListener('keydown', onKey);
  runSlide(i);
}

function stop() {
  clearTimers();
  active.value = false;
  window.removeEventListener('keydown', onKey);
  applyLayout();
}

// Shift+P toggles the deck from anywhere, as in the demo.
window.addEventListener('keydown', (e) => {
  if (e.key === 'P' && e.shiftKey && !modified(e) && !inField(e)) {
    e.preventDefault();
    if (active.value) stop();
    else start(index.value);
  }
});

/**
 * `?presentatie` in the address opens the deck on load, at slide 1 or at `?presentatie=6`.
 * A link to share with whoever presents, without knowing the shortcut.
 */
export function startFromAddress() {
  const value = new URLSearchParams(window.location.search).get('presentatie');
  if (value === null) return;
  const n = Number.parseInt(value, 10);
  start(Number.isFinite(n) && n > 0 ? n - 1 : 0);
}

export function usePresentation() {
  return { active, index, current, total, isFull, start, stop, next, prev, goTo: runSlide };
}

export { slides };

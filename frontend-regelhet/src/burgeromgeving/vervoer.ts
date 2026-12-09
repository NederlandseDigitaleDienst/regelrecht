// The transport of the citizen's entry (burger.html): how its calls reach
// the server, how the citizen gets in, and how they leave. The screens
// (src/burger/), the shell and the router know only this interface, so a
// test can mount the shell with a transport of its own. The web build
// carries vervoer/cookie.ts: plain HTTP with the session cookie, getting in
// through the login.
import type { Component } from 'vue';
import type { RouterHistory } from 'vue-router';
import type { Sessie } from '../gedeeld/sessie';

/** Whether the citizen is in, and under what name. */
export interface Toegang {
  binnen: boolean;
  naam: string | null;
  /** What went wrong when the server could not say, such as an outage; then the citizen is not sent to log in. */
  storing?: string;
}

export interface Vervoer {
  /** The session for every call; `bijGeenToegang` runs when the citizen has to get in again. */
  sessie(bijGeenToegang: (reden: string) => void): Sessie;
  /** Whether the citizen is in. */
  toegang(): Promise<Toegang>;
  /** The screen to get in: the login. */
  toegangScherm: () => Promise<Component>;
  /** The menu item to leave, and what it does. */
  afmelden: { tekst: string; doe: () => Promise<void> };
  /** A line under every screen once the citizen is in, or ''. */
  onderschrift(): string;
  /** How the router keeps its place. */
  history(): RouterHistory;
}

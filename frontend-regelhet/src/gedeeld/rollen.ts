// The roles of a UI spec (`role` of an element) on the two sides of RegelHet.
// A UI spec names its roles in its own words; RegelHet knows a citizen and a
// ladder of employees (reader < handler < decider < admin). A role of the general
// administrative law that names whoever applies or objects is the citizen's,
// and so is the role of an element that fills in an element of such a role
// (`rol_generiek`, from `builds_on`): an executor may call its applicant what
// it likes. A role that decides is the decider's, and one that handles an
// application is the handler's, from that step up; every other role is for
// every employee, the reader included.
//
// The role lists below assume one division of roles, and the outcome of a
// case is a boolean (`toegewezen` in keten.ts): issue #2143.

/** The roles that are the citizen's side. */
export const BURGERROLLEN = ['aanvrager', 'belanghebbende', 'burger', 'indiener'];

/** The roles of a UI spec that take the decision. */
export const BESLISROLLEN = ['beslisser', 'bestuursorgaan'];

/** The roles of a UI spec that handle an application without deciding on it. */
export const BEHANDELROLLEN = ['behandelaar'];

/** The ladder of employees as `GET /api/ik` names its steps (`niveau`), lowest first. */
export const NIVEAUS = ['lezer', 'behandelaar', 'beslisser', 'admin'] as const;

/** Whether an employee at `niveau` holds at least the step `minimaal`: a step holds the steps under it. */
export function heeftNiveau(niveau: string | null | undefined, minimaal: (typeof NIVEAUS)[number]): boolean {
  const i = NIVEAUS.indexOf(niveau as (typeof NIVEAUS)[number]);
  return i >= 0 && i >= NIVEAUS.indexOf(minimaal);
}

/** Whether an element of role `rol` (filling in one of `rolGeneriek`) is for the citizen. Without a role it is for no side in particular. */
export const voorBurger = (rol: string | undefined, rolGeneriek?: string): boolean =>
  (!!rol && BURGERROLLEN.includes(rol)) || (!!rolGeneriek && BURGERROLLEN.includes(rolGeneriek));

/**
 * Whether an employee at `niveau` (one of [`NIVEAUS`]) sees an element of
 * role `rol`: a citizen's element never, a deciding one from the decider up,
 * a handling one from the handler up, any other one always.
 */
export function voorMedewerker(rol: string | undefined, niveau: string | null | undefined, rolGeneriek?: string): boolean {
  if (!rol || voorBurger(rol, rolGeneriek)) return false;
  if (BESLISROLLEN.includes(rol)) return heeftNiveau(niveau, 'beslisser');
  if (BEHANDELROLLEN.includes(rol)) return heeftNiveau(niveau, 'behandelaar');
  return !!niveau;
}

/**
 * Welke besluiten een artikel neemt, en waarop een hook aanhaakt.
 *
 * `produces` komt in twee vormen voor:
 *  - oud: één object, `{ legal_character: BESCHIKKING, decision_type: ... }`;
 *  - nieuw: een lijst, `[{ type: AANVRAAG, requests: ... }, { type: BESCHIKKING, decision_type: ... }]`.
 * Een hook haakt aan op `applies_to.legal_character` (een besluit) of op
 * `applies_to.submission` (een aanvraag). Beide geven hier dezelfde sleutel.
 */
export function besluitSoorten(produces) {
  if (!produces) return [];
  if (Array.isArray(produces)) return produces.map((p) => p?.type ?? p?.legal_character).filter(Boolean);
  return produces.legal_character ? [produces.legal_character] : [];
}

export function haaktOp(appliesTo) {
  return appliesTo?.legal_character ?? appliesTo?.submission ?? null;
}

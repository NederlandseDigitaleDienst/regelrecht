/** Read what an `nldd-*` field reports: in the event's detail, or on the element itself. */
type FieldEvent = Event & { detail?: { value?: unknown; checked?: unknown } | null };
type FieldElement = { value?: unknown; checked?: unknown } | null;

export function eventValue(event: Event): string {
  const e = event as FieldEvent;
  return String(e.detail?.value ?? (e.target as FieldElement)?.value ?? '');
}

export function eventChecked(event: Event): boolean {
  const e = event as FieldEvent;
  return Boolean(e.detail?.checked ?? (e.target as FieldElement)?.checked);
}

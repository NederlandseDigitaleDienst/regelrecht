// What the analysis of a package records as a deliberate choice, so the test track does not
// count it as a blind spot: articles accepted without logic, with their reason, and accepted
// markings (RFC-031), with how they are handled.
export function acceptedOf(pakket) {
  const withoutLogic = (pakket.analyse?.zonder_logica_aanvaard ?? []).map((a) => ({
    regelwerk: a.regelwerk,
    artikel: String(a.artikel),
    reden: a.reden,
  }));
  const markings = (pakket.analyse?.markeringen ?? [])
    .filter((m) => m.aanvaard)
    .map((m) => ({ regelwerk: m.regelwerk, artikel: String(m.artikel), reden: `Aanvaarde markering: ${m.behandeling ?? m.omschrijving}` }));
  return [...withoutLogic, ...markings];
}

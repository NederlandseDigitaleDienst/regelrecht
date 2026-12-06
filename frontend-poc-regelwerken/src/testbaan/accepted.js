// What the analysis of a package records as a deliberate choice, so the test track does not
// count it as a blind spot. Two different things, kept apart because they are signed apart:
//   withoutLogic  articles with text that deliberately carry no logic, each with a reason
//   markings      accepted markings (RFC-031): logic that deliberately does not close, with how
//                 it is handled
export function acceptedOf(pakket) {
  return {
    withoutLogic: (pakket.analyse?.zonder_logica_aanvaard ?? []).map((a) => ({
      regelwerk: a.regelwerk,
      artikel: String(a.artikel),
      reden: a.reden,
    })),
    markings: (pakket.analyse?.markeringen ?? [])
      .filter((m) => m.aanvaard)
      .map((m) => ({ regelwerk: m.regelwerk, artikel: String(m.artikel), behandeling: m.behandeling ?? m.omschrijving })),
  };
}

/** The same two lists, read back from a round manifest, to drive that round again. */
export function acceptedFromManifest(manifest) {
  const d = manifest.dekking ?? {};
  return {
    withoutLogic: (d.aanvaard_zonder_logica ?? []).map((a) => ({ regelwerk: a.regelwerk, artikel: a.artikel, reden: a.reden })),
    markings: (d.aanvaarde_markeringen ?? []).map((m) => ({ regelwerk: m.regelwerk, artikel: m.artikel, behandeling: m.behandeling })),
  };
}

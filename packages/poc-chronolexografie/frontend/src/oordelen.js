/**
 * De oordelen die het beslissende artikel zelf aan het bestuursorgaan vraagt,
 * zoals bij Awb 7:11 of de indiener belanghebbende is. Welke dat zijn, zegt
 * het formulier van dat besluit (`vormen`), dus de wet; dit bestand noemt er
 * geen bij naam.
 */

/**
 * Wat het bestuursorgaan over `velden` oordeelt, met de waarden van het
 * formulier. Een schakelaar die uit staat, zegt nee, zoals bij een besluit:
 * een te laat bezwaar wordt dan niet stil verschoonbaar. Een ander veld dat
 * leeg bleef, zoals de grond waarop van het horen is afgezien (Awb 7:12),
 * gaat niet mee: nee is geen tekst.
 */
export const eigenOordelen = (velden, waarden) =>
  Object.fromEntries(
    velden
      .map((v) => [v.naam, waarden[v.naam] ?? (v.type === 'boolean' && !v.mag_leeg ? false : undefined)])
      .filter(([, w]) => w !== undefined),
  );

/**
 * Wat het besluit `besluit` over `velden` vastlegde, om een nieuw besluit op
 * dezelfde indiening mee te beginnen. Het nieuwe besluit legt zijn eigen
 * oordelen vast: de bezoeker ziet ze en kan ze wijzigen, de cel vult niets
 * zelf in.
 */
export const eerdereOordelen = (besluit, velden) =>
  Object.fromEntries(
    velden
      .filter((v) => besluit?.fields && v.naam in besluit.fields)
      .map((v) => [v.naam, besluit.fields[v.naam]]),
  );

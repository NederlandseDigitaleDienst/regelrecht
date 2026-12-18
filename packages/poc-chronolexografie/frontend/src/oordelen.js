/**
 * De oordelen die het beslissende artikel zelf aan het bestuursorgaan vraagt,
 * zoals bij Awb 7:11 of de indiener belanghebbende is. Welke dat zijn, zegt
 * het formulier van dat besluit (`vormen`), dus de wet; dit bestand noemt er
 * geen bij naam.
 */

/**
 * Wat het bestuursorgaan over `velden` oordeelt, met de waarden van het
 * formulier. Een schakelaar die uit staat, zegt nee, zoals bij een besluit:
 * een te laat bezwaar wordt dan niet stil verschoonbaar. Een leeg veld van
 * een ander type, zoals de grond waarop van horen is afgezien, geeft niets:
 * nee past daar niet, en de wet zegt of het leeg mag.
 */
export const eigenOordelen = (velden, waarden) =>
  Object.fromEntries(
    velden.flatMap((v) => {
      const waarde = waarden[v.naam];
      if (waarde != null) return [[v.naam, waarde]];
      return v.type === 'boolean' ? [[v.naam, false]] : [];
    }),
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

/**
 * Wat het formulier van een handeling vraagt: de velden van het feit, dan de
 * bevindingen die de hooks op die handeling aan haar bestuursorgaan vragen.
 */
export const handelingVelden = (handeling) => [...handeling.velden, ...(handeling.bevindingen ?? [])];

/**
 * Wat wie een handeling vastlegt meegeeft: de velden van het feit en de
 * bevindingen die de hooks op die handeling aan haar bestuursorgaan vragen
 * (`bevindingen`, zoals het eigen oordeel van het college bij de afgifte van
 * een kaart), met de waarden van het formulier. Een schakelaar die uit staat,
 * zegt nee waar het veld niet leeg mag; anders blijft een leeg veld weg.
 */
export const handelingWaarden = (handeling, ingevuld) =>
  Object.fromEntries(
    handelingVelden(handeling)
      .map((v) => [v.naam, ingevuld[v.naam] ?? (v.type === 'boolean' && !v.mag_leeg ? false : undefined)])
      .filter(([, v]) => v !== undefined),
  );

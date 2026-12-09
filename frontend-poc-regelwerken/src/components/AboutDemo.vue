<script setup>
// The caveat of this proof of concept: what is real, what is imitated, and which design
// decisions it rests on. Every poc carries a status and a caveat (AGENTS.md).
</script>

<template>
  <nldd-rich-text>
    <p>
      Deze verkenning gaat over validatie en attestatie. De stelling: verantwoordelijkheid nemen voor een
      interpretatie van het recht kan alleen als je de regels laat rekenen, in de keten waarin ze werken.
      Scenario's op losse regels zijn daarvoor niet genoeg, want ze kunnen allemaal groen zijn terwijl
      delen van de regels nooit geraakt worden.
    </p>
    <p>
      Daarom rijden regelwerken hier eerst rondes op een <strong>testbaan</strong>. Elke ronde laadt een
      vastgepinde bouwstand in de echte engine, rijdt alle scenario's en laat zien wat ze niet raken.
      Wat rood is of blind blijft, gaat terug de pitstraat in. Alleen een ronde die groen is en gedekt,
      kan nu naar de <strong>keuring</strong>. Daar stelt de bestuurder de regelwerken vast door te
      ondertekenen, en ondertekent het manifest van die ronde mee. De drie gepubliceerde pakketten zijn
      eerder gekeurd, een paar nog met blinde vlekken; de winkel laat dat zien als waarschuwing. Daarna kan iedereen nagaan of wat in de winkel
      staat <em>echt</em> is, en waarop het <em>rust</em>: je browser rijdt de ronde opnieuw.
    </p>
    <p>De regelwerken, de organisaties en de besluiten zijn verzonnen.</p>
    <h3>Echt</h3>
    <ul>
      <li>De engine: dezelfde RegelRecht-engine als in de editor, als WebAssembly in je browser.</li>
      <li>De scenario's: in de canonieke Gherkin-taal van RegelRecht, met de gedeelde runner van de editor en de demo.</li>
      <li>De dekking: uit het spoor van de engine, per artikel, per uitkomst en per tak van elke IF. De operanden van AND/OR en MIN/MAX worden nog niet gevolgd.</li>
      <li>Het rondemanifest: canoniek geschreven en gehasht. Dezelfde bouwstand, dezelfde scenario's en dezelfde engineversie geven hetzelfde manifest.</li>
      <li>De vingerafdruk per regelwerk (SHA-256 over de bytes, gelijk aan de regulation_hash van de engine).</li>
      <li>Het manifest in canoniek JSON (JCS, RFC 8785).</li>
      <li>De in-toto-verklaring in een DSSE-envelop, ondertekend met Ed25519.</li>
      <li>Het transparantielog als Merkle-boom met inclusiebewijzen (RFC 9162).</li>
      <li>De controle: je browser rekent alles zelf na met de publieke sleutels. In deze demo draaien de CA, de tijdstempeldienst en het log wel in dezelfde browser, en de actuele boomkop komt van dat log zelf.</li>
    </ul>
    <h3>Nagebootst</h3>
    <ul>
      <li>De certificaten komen van een fictieve Demo-CA, niet van PKIoverheid of een eIDAS-verlener.</li>
      <li>Het tijdstempel is een vereenvoudigd token, en voor de al gepubliceerde regelwerken teruggezet op hun besluitdatum.</li>
      <li>De sleutels bestaan alleen in dit browsertabblad en verdwijnen bij herladen.</li>
      <li>De post-quantumhelft van een hybride handtekening (ML-DSA-65) ontbreekt, omdat de browser die nog niet kan zetten.</li>
      <li>De rondes zijn vooraf vastgelegd in het testcorpus; in productie komen ze uit de validatiecycli van een traject en rijdt CI ze.</li>
      <li>Letter-getrouwheid van de tekst zelf (komt de artikeltekst overeen met de bekendgemaakte tekst?) wordt niet nagerekend: bij verzonnen regelingen is er geen bron.</li>
    </ul>
    <h3>Waar het op steunt</h3>
    <ul>
      <li>RFC-044: een regelwerk is één regeling met een eigen $id, en elke versie is een bestand.</li>
      <li>RFC-013: de regulation_hash in het uitvoeringsbewijs, waardoor een besluit terug te voeren is op de vaststelling.</li>
      <li>RFC-002 en RFC-042: bevoegdheid volgt uit de wet, niet uit de handtekening, en een verordening is een besluit van de raad.</li>
      <li>RFC-003: een gemeentelijk regelwerk vult open termen van de wet in.</li>
      <li>RFC-010: de winkel is een uitgever, geen wetgever.</li>
      <li>RFC-031: markeringen die het bestuursorgaan aanvaardt, ondertekent het mee.</li>
      <li>RFC-036: afwezig is niet hetzelfde als onbekend. Een register dat niets aanlevert, geeft geen nul maar een onbekende uitkomst.</li>
    </ul>
    <h3>Open</h3>
    <ul>
      <li>Welke juridische status een vastgesteld regelwerk heeft (werkpakket "Juridische status van een regelwerk").</li>
      <li>Hoe intrekking werkt: als eigen vermelding in het log, los van valid_to in het regelwerk.</li>
      <li>Welke blinde vlekken een bestuurder mag aanvaarden, en wie dat beslist. Hier volgt het juridisch toetsingskader uit de demo, in plaats van andersom.</li>
      <li>Hergebruik: hoe een gemeente een gekeurd onderdeel van een andere overneemt, en het in haar eigen keten opnieuw laat keuren.</li>
    </ul>
  </nldd-rich-text>
</template>

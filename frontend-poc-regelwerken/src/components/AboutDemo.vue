<script setup>
// The caveat of this proof of concept: what is real, what is imitated, and which design
// decisions it rests on. Every poc carries a status and a caveat (AGENTS.md).
</script>

<template>
  <nldd-rich-text>
    <p>
      Deze verkenning laat zien wat er technisch nodig is als een bestuurder de regelwerken van zijn
      organisatie vaststelt en publiceert, zodat iedereen daarna zelf kan nagaan dat ze echt zijn. De
      regelwerken, de organisaties en de besluiten zijn verzonnen.
    </p>
    <h3>Echt</h3>
    <ul>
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
    </ul>
    <h3>Waar het op steunt</h3>
    <ul>
      <li>RFC-044: een regelwerk is één regeling met een eigen $id, en elke versie is een bestand.</li>
      <li>RFC-013: de regulation_hash in het uitvoeringsbewijs, waardoor een besluit terug te voeren is op de vaststelling.</li>
      <li>RFC-002 en RFC-042: bevoegdheid volgt uit de wet, niet uit de handtekening, en een verordening is een besluit van de raad.</li>
      <li>RFC-003: een gemeentelijk regelwerk vult open termen van de wet in.</li>
      <li>RFC-010: de winkel is een uitgever, geen wetgever.</li>
      <li>RFC-031: markeringen die het bestuursorgaan aanvaardt, ondertekent het mee.</li>
    </ul>
    <h3>Open</h3>
    <ul>
      <li>Welke juridische status een vastgesteld regelwerk heeft (werkpakket "Juridische status van een regelwerk").</li>
      <li>Hoe intrekking werkt: als eigen vermelding in het log, los van valid_to in het regelwerk.</li>
    </ul>
  </nldd-rich-text>
</template>

De schermen van RegelHet: de omgeving voor burgers, de backoffice van de uitvoerder en het beheerpaneel. Hoe de server werkt, staat op de docs-pagina `docs/src/content/docs/components/regelhet.md`.

De server bewaart de kronieken voorlopig alleen in het geheugen. Een burger en een medewerker zien daarom alleen dezelfde stukken als één proces beide kanten bedient (`REGELHET_SURFACE=all`, de standaard). Twee aparte instanties, een voor `burger` en een voor `backoffice`, delen niets totdat de opslag in PostgreSQL er is.

`npm run build -w frontend-regelhet` bouwt per kant een bundel in `dist/all`, `dist/burger` en `dist/backoffice`.

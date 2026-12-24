/**
 * Waar de presentatie staat, gedeeld tussen de presentatie en de pill in de balk.
 * De dia blijft bewaard zolang het browsertabblad open is: na een uitstap naar
 * de demo ga je verder waar je was.
 */
import { reactive, watch } from 'vue';

const DIA = 'poc-%%SLUG%%-dia';
const AANTAL = 'poc-%%SLUG%%-aantal';
const lees = (k) => { try { return Number(sessionStorage.getItem(k)) || 0; } catch { return 0; } };
const schrijf = (k, v) => { try { sessionStorage.setItem(k, String(v)); } catch { /* geen opslag: niet erg */ } };

export const stand = reactive({
  dia: lees(DIA), // index van de huidige dia
  aantal: lees(AANTAL), // 0 zolang de presentatie nog niet geopend is
  terug: '/regelwerken', // het tabblad van de demo waar "Sluit presentatie" naartoe gaat
});
watch(() => stand.dia, (n) => schrijf(DIA, n));
watch(() => stand.aantal, (n) => schrijf(AANTAL, n));

// Elke URL die de app zelf ophaalt, relatief aan waar hij gemonteerd is:
// '/' los, '/<slug>/' straks achter het poc-portaal.
export const b = (pad) => import.meta.env.BASE_URL + String(pad).replace(/^\//, '');

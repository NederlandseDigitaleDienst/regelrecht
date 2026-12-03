/**
 * Group the body blocks of a `kaarten` or `stappen` slide into rows of cards.
 * A `##` heading starts a card; the blocks after it, up to the next heading,
 * are its text. A `###` heading right before a `##` is that card's label.
 * A horizontal rule (`---`) starts a new row. Blocks before the first card of
 * a row go into that row's `lead`, so nothing a speaker writes disappears.
 */
export function groupCards(blocks) {
  const rows = [{ lead: [], cards: [] }];
  let label = null;
  const row = () => rows[rows.length - 1];
  const place = (b) => {
    const r = row();
    if (r.cards.length) r.cards[r.cards.length - 1].body.push(b);
    else r.lead.push(b);
  };
  const flushLabel = () => {
    if (label) place(label);
    label = null;
  };
  for (const b of blocks) {
    const t = b.token;
    if (t.type === 'hr') {
      flushLabel();
      if (row().cards.length || row().lead.length) rows.push({ lead: [], cards: [] });
    } else if (t.type === 'heading' && t.depth === 3) {
      flushLabel();
      label = b;
    } else if (t.type === 'heading' && t.depth === 2) {
      row().cards.push({ label, heading: b, body: [] });
      label = null;
    } else {
      flushLabel();
      place(b);
    }
  }
  flushLabel();
  return rows.filter((r) => r.cards.length || r.lead.length);
}

/** `kern: 2` or `kern: [1, 3]` in the frontmatter, as a set of 1-based card numbers. */
export function cardSet(value) {
  const list = Array.isArray(value) ? value : value == null ? [] : [value];
  return new Set(list.map(Number).filter((n) => Number.isInteger(n) && n > 0));
}

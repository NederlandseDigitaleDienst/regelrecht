/**
 * Group the body blocks of a `kaarten` or `stappen` slide into rows of cards.
 * A `##` heading starts a card; the blocks after it, up to the next heading,
 * are its text. A `###` heading right before a `##` is that card's label.
 * A horizontal rule (`---`) starts a new row. Blocks before the first card go
 * into `intro`, so nothing a speaker writes disappears.
 */
export function groupCards(blocks) {
  const intro = [];
  const rows = [[]];
  let label = null;
  for (const b of blocks) {
    const t = b.token;
    if (t.type === 'hr') {
      if (rows[rows.length - 1].length) rows.push([]);
      label = null;
    } else if (t.type === 'heading' && t.depth === 3) {
      label = b;
    } else if (t.type === 'heading' && t.depth === 2) {
      rows[rows.length - 1].push({ label, heading: b, body: [] });
      label = null;
    } else {
      const row = rows[rows.length - 1];
      if (row.length) row[row.length - 1].body.push(b);
      else intro.push(b);
    }
  }
  return { intro, rows: rows.filter((r) => r.length) };
}

/** `kern: 2` or `kern: [1, 3]` in the frontmatter, as a set of 1-based card numbers. */
export function cardSet(value) {
  const list = Array.isArray(value) ? value : value == null ? [] : [value];
  return new Set(list.map(Number).filter((n) => Number.isInteger(n) && n > 0));
}

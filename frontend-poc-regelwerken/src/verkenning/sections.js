// The exploration note as sections: the text before the first `## ` heading is the lead, and
// every `## ` heading starts a section whose anchor (data-highlight) is its slug. The
// presentation points at those anchors; the test reads them from here too.
import { marked } from 'marked';
import source from './drie-lagen.md?raw';

/** "Drie lagen, drie gewichten" → "drie-lagen-drie-gewichten". */
export function slug(heading) {
  return heading
    .toLowerCase()
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
}

/** The lead and the sections of a note in markdown, each section with its HTML. */
export function sectionsOf(markdown) {
  const [lead, ...rest] = markdown.split(/^## /m);
  return {
    lead: lead.trim(),
    sections: rest.map((part) => {
      const [heading, ...body] = part.split('\n');
      return { heading: heading.trim(), anchor: slug(heading), html: marked.parse(body.join('\n')) };
    }),
  };
}

export const note = sectionsOf(source);

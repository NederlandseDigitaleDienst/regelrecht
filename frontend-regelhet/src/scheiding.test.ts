// @vitest-environment node
// The public side stays apart from the back office, so it is bundled on its
// own in the citizen's entry (src/burgeromgeving/, burger.html): no module of
// burger/ imports one of backoffice/ or names a back-office route, and none
// says how a request proves who sends it (that is gedeeld/sessie.ts). What
// both sides share, in gedeeld/, imports neither side. And the citizen's
// entry, every module it reaches, holds nothing of the back office. The back
// office has its own entry (src/backofficeomgeving/, backoffice.html): no
// module of backoffice/ imports one of burger/ or names a citizen's route,
// and nothing the entry reaches is of the public side. The combined entry
// (main.ts) is the only one that carries both.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const src = dirname(fileURLToPath(import.meta.url));

function bestanden(map: string): string[] {
  return readdirSync(map).flatMap((naam) => {
    const pad = join(map, naam);
    if (statSync(pad).isDirectory()) return bestanden(pad);
    return /\.(ts|vue)$/.test(naam) && !naam.endsWith('.test.ts') ? [pad] : [];
  });
}

/** The modules `pad` imports, as written. */
const imports = (pad: string): string[] =>
  [...readFileSync(pad, 'utf8').matchAll(/(?:from|import)\s*\(?\s*['"]([^'"]+)['"]/g)].map((m) => m[1] ?? '');

describe('the public side', () => {
  const burger = bestanden(join(src, 'burger'));

  it('has modules to check', () => {
    expect(burger.length).toBeGreaterThan(3);
  });

  it.each(burger.map((p) => [relative(src, p), p]))('%s imports nothing of the back office or the login', (_, pad) => {
    for (const m of imports(pad)) {
      expect(m, m).not.toMatch(/backoffice|inloggen/);
    }
  });

  it.each(burger.map((p) => [relative(src, p), p]))('%s names no back-office route and no cookie', (_, pad) => {
    const tekst = readFileSync(pad, 'utf8');
    expect(tekst).not.toContain('/api/backoffice');
    expect(tekst).not.toMatch(/document\.cookie|credentials/);
  });
});

describe('the back office', () => {
  const backoffice = bestanden(join(src, 'backoffice'));

  it('has modules to check', () => {
    expect(backoffice.length).toBeGreaterThan(3);
  });

  it.each(backoffice.map((p) => [relative(src, p), p]))('%s imports nothing of the public side', (_, pad) => {
    for (const m of imports(pad)) {
      expect(m, m).not.toMatch(/(^|\/)(burger|burgeromgeving)\//);
    }
  });

  it.each(backoffice.map((p) => [relative(src, p), p]))("%s names no citizen's route", (_, pad) => {
    const tekst = readFileSync(pad, 'utf8');
    expect(tekst).not.toMatch(/\/api\/(dossier|indieningen)|['"`]\/burger/);
  });
});

describe('what both sides share', () => {
  it.each(bestanden(join(src, 'gedeeld')).map((p) => [relative(src, p), p]))('%s imports neither side', (_, pad) => {
    for (const m of imports(pad)) expect(m, m).not.toMatch(/\.\.\/(burger|backoffice|inloggen)\//);
  });
});

/** `m` as imported from `pad`, as a file, or null when it is a package. */
function resolve(pad: string, m: string): string | null {
  if (!m.startsWith('.')) return null;
  const basis = join(dirname(pad), m);
  for (const kandidaat of [basis, `${basis}.ts`, `${basis}.vue`, join(basis, 'index.ts')]) {
    if (existsSync(kandidaat) && statSync(kandidaat).isFile()) return kandidaat;
  }
  throw new Error(`${relative(src, pad)} imports ${m}, which does not resolve`);
}

/** Every module of src/ the entry `entry` (a path under src/) reaches, as paths under src/. */
function bundel(entry = join('burgeromgeving', 'main.ts')): string[] {
  const gezien = new Set<string>();
  const te = [join(src, entry)];
  while (te.length) {
    const pad = te.pop() as string; // the loop runs while `te` is not empty
    if (gezien.has(pad)) continue;
    gezien.add(pad);
    for (const m of imports(pad)) {
      const doel = resolve(pad, m);
      if (doel) te.push(doel);
    }
  }
  return [...gezien].map((p) => relative(src, p));
}

describe('the citizen entry', () => {
  const web = bundel();

  it('reaches the citizen screens and the login, and nothing of the back office', () => {
    expect(web).toContain(join('burger', 'routes.ts'));
    expect(web).toContain(join('inloggen', 'DigidSimulatieView.vue'));
    for (const m of web) expect(m, m).not.toMatch(/^backoffice\//);
  });
});

describe('the back-office entry', () => {
  const backoffice = bundel(join('backofficeomgeving', 'main.ts'));

  it('reaches the back-office screens, the login and the shell', () => {
    expect(backoffice).toContain(join('backoffice', 'routes.ts'));
    expect(backoffice).toContain(join('backoffice', 'WerkvoorraadView.vue'));
    expect(backoffice).toContain(join('inloggen', 'InloggenView.vue'));
    expect(backoffice).toContain('App.vue');
  });

  it('reaches nothing of the public side', () => {
    for (const m of backoffice) {
      expect(m, m).not.toMatch(/^(burger|burgeromgeving)\//);
      expect(m, m).not.toBe('main.ts');
    }
  });
});

describe('the combined entry', () => {
  // The largest graph to walk, both sides at once: on a busy machine it takes
  // longer than the five seconds a test gets by default.
  it('is the one that reaches both sides', { timeout: 20_000 }, () => {
    const beide = bundel('main.ts');
    expect(beide).toContain(join('burger', 'routes.ts'));
    expect(beide).toContain(join('backoffice', 'routes.ts'));
  });
});

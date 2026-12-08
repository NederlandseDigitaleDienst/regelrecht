import type { InjectionKey } from 'vue';

/** The words YamlNode adds around the document: counts, a fold link, a tooltip. */
export interface YamlTreeLabels {
  /** Folded list: "3 items". */
  items: (n: number) => string;
  /** Folded mapping without a better hint: "6 fields". */
  fields: (n: number) => string;
  /** Folded article: "article 4". */
  article: (number: string) => string;
  /** Tooltip on a link to another law. */
  open: (lawId: string) => string;
  more: string;
  less: string;
}

/** What the tree said before it could be translated; the default for a page that provides nothing. */
export const DUTCH_YAML_TREE_LABELS: YamlTreeLabels = {
  items: (n) => `${n} ${n === 1 ? 'item' : 'items'}`,
  fields: (n) => `${n} velden`,
  article: (number) => `artikel ${number}`,
  open: (lawId) => `Open ${lawId}`,
  more: 'meer',
  less: 'minder',
};

export const YAML_TREE_LABELS: InjectionKey<YamlTreeLabels> = Symbol('yaml-tree-labels');

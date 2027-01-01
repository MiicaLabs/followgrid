// Translates the French page into another language, text node by text node.
// Lookups use the whitespace-normalised French string, so the French page stays the single source.
import { parse, serialize, type DefaultTreeAdapterMap } from 'parse5';

type Node = DefaultTreeAdapterMap['node'];
type ParentNode = DefaultTreeAdapterMap['parentNode'];
type Element = DefaultTreeAdapterMap['element'];
type Template = DefaultTreeAdapterMap['template'];
type TextNode = DefaultTreeAdapterMap['textNode'];

export interface Locale {
  lang: string;
  strings: Record<string, string>;
  /** Strings identical in every language: brands, names, code. */
  keep: Set<string>;
}

const RAW_TEXT = new Set(['script', 'style']);
const TEXT_ATTRIBUTES = new Set(['aria-label', 'alt', 'title', 'placeholder']);
const HAS_LETTER = /\p{L}/u;

export const normalize = (value: string) => value.replace(/\s+/g, ' ').trim();

const isElement = (node: Node): node is Element => 'attrs' in node;
const isText = (node: Node): node is TextNode => node.nodeName === '#text';
const isParent = (node: Node): node is ParentNode => 'childNodes' in node;
const isTemplate = (node: Node): node is Template => 'content' in node;

// <meta content> only carries copy on the description and social tags.
const isCopyMeta = (node: Element) =>
  node.nodeName === 'meta' &&
  node.attrs.some(
    ({ name, value }) => (name === 'name' && value === 'description') || (name === 'property' && value.startsWith('og:')),
  );

/** @param html French document. */
export function localize(html: string, { lang, strings, keep }: Locale): { html: string; missing: string[] } {
  const missing = new Set<string>();

  const translate = (value: string) => {
    const key = normalize(value);
    if (!HAS_LETTER.test(key) || keep.has(key)) return value;
    const translated = strings[key];
    if (translated === undefined) {
      missing.add(key);
      return value;
    }
    return value.match(/^\s*/)![0] + translated + value.match(/\s*$/)![0];
  };

  const visit = (node: ParentNode) => {
    if (isElement(node)) {
      for (const attr of node.attrs) {
        if (TEXT_ATTRIBUTES.has(attr.name) || (attr.name === 'content' && isCopyMeta(node))) {
          attr.value = translate(attr.value);
        }
      }
      if (node.nodeName === 'html') node.attrs.find((attr) => attr.name === 'lang')!.value = lang;

      // Docs links stay in the reader's language.
      const docsLink = node.nodeName === 'a' && node.attrs.find((attr) => attr.name === 'href' && attr.value.startsWith('/docs'));
      if (docsLink) docsLink.value = `/${lang}${docsLink.value}`;

      // Language switcher: the current page's link carries aria-current.
      const linkLang = node.attrs.find((attr) => attr.name === 'data-lang')?.value;
      if (linkLang) {
        node.attrs = node.attrs.filter((attr) => attr.name !== 'aria-current');
        if (linkLang === lang) node.attrs.push({ name: 'aria-current', value: 'page' });
      }
    }

    if (RAW_TEXT.has(node.nodeName)) return;
    for (const child of node.childNodes) {
      if (isText(child)) child.value = translate(child.value);
      else if (isParent(child)) visit(child);
    }
    if (isTemplate(node)) visit(node.content);
  };

  const document = parse(html);
  visit(document);
  return { html: serialize(document), missing: [...missing] };
}

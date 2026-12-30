// Typed here, since the app's TypeScript config has no Node types.
interface NodeFs {
  readFileSync: (path: string, encoding: 'utf8') => string;
}
interface NodeUrl {
  fileURLToPath: (url: string) => string;
}

const REDUCED_MOTION = '(prefers-reduced-motion: reduce)';

/**
 * Puts the real rules of a CSS module on the page. `file` is its path from
 * `src/`.
 *
 * Vitest replaces every CSS import, `?raw` included, with nothing, so the
 * file is read from disk. Its class names are changed to the ones the
 * component gets from its own import, and jsdom's `getComputedStyle` then
 * answers from the stylesheet: remove a rule and the test fails.
 *
 * jsdom has no media features to switch, so the `prefers-reduced-motion`
 * block is applied in its place in the file, or left out. jsdom does not
 * lay out or run animations either: only declared values can be checked.
 */
export async function applyStyles(
  file: string,
  classNames: Record<string, string>,
  { reducedMotion = false }: { reducedMotion?: boolean } = {},
): Promise<CSSStyleSheet> {
  const { readFileSync } = await vi.importActual<NodeFs>('node:fs');
  const { fileURLToPath } = await vi.importActual<NodeUrl>('node:url');
  const path = fileURLToPath(import.meta.url.replace(/[^/]*$/, `../${file}`));
  const source = addSheet(readFileSync(path, 'utf8'));

  const rules = [...source.cssRules].flatMap((rule) => {
    if (!(rule instanceof CSSMediaRule)) return [rule];
    if (rule.conditionText !== REDUCED_MOTION) {
      throw new Error(`unexpected @media ${rule.conditionText}`);
    }
    return reducedMotion ? [...rule.cssRules] : [];
  });
  const css = rules.map((rule) =>
    rule instanceof CSSStyleRule
      ? `${scoped(rule.selectorText, classNames)} { ${rule.style.cssText} }`
      : rule.cssText,
  );
  source.ownerNode?.parentNode?.removeChild(source.ownerNode);
  return addSheet(css.join('\n'));
}

/** Removes everything `applyStyles` added. */
export function removeStyles() {
  for (const style of document.querySelectorAll('style')) style.remove();
}

/** The steps of a `@keyframes` rule, as `{ '0%': style }`. */
export function keyframes(
  sheet: CSSStyleSheet,
  name: string,
): Record<string, CSSStyleDeclaration> {
  const rule = [...sheet.cssRules].find(
    (r): r is CSSKeyframesRule =>
      r instanceof CSSKeyframesRule && r.name === name,
  );
  if (rule === undefined) throw new Error(`no @keyframes ${name}`);
  return Object.fromEntries(
    [...rule.cssRules]
      .filter((step) => step instanceof CSSKeyframeRule)
      .map((step) => [step.keyText, step.style]),
  );
}

function addSheet(css: string): CSSStyleSheet {
  const style = document.createElement('style');
  style.textContent = css;
  document.head.append(style);
  if (style.sheet === null) throw new Error('stylesheet not parsed');
  return style.sheet;
}

function scoped(selector: string, classNames: Record<string, string>): string {
  return selector.replace(
    /\.([a-z][\w-]*)/gi,
    (_, name: string) => `.${classNames[name] ?? name}`,
  );
}

function focusFirst(selectors: string[]) {
  for (const selector of selectors) {
    const element = document.querySelector<HTMLElement>(selector);
    if (element) return element.focus();
  }
}

/** Focuses the first of these that is on the page once the next render is done. */
export const focusLater = (...selectors: string[]) => setTimeout(() => focusFirst(selectors));

/** The same, only when what held the focus left the page: a keyboard user goes on from there. */
export const focusIfLost = (...selectors: string[]) =>
  setTimeout(() => {
    if (document.activeElement === document.body) focusFirst(selectors);
  });

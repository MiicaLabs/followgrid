import { createSignal, onSettled } from "solid-js";

/** Whether a page has scrolled past the mark at its top: its fixed header then takes a hairline. */
export function createScrolledPast(mark: () => Element) {
  const [scrolled, setScrolled] = createSignal(false);
  onSettled(() => {
    const observer = new IntersectionObserver(([entry]) => setScrolled(!entry!.isIntersecting));
    observer.observe(mark());
    return () => observer.disconnect();
  });
  return scrolled;
}

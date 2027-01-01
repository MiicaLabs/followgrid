/** One centred column: a drawing, then what it means that there is nothing here. Inside a meeting it hangs from the
    tab, not from the middle of the pane. */
export function EmptyPage(props: { text: string }) {
  return (
    <div class="m-auto flex max-w-[420px] flex-col items-center gap-3 text-center text-balance text-text-secondary in-[.meeting-detail]:pt-10">
      <svg
        class="max-w-full flex-none fill-none stroke-step-dot stroke-[1.5]"
        stroke-linecap="round"
        stroke-linejoin="round"
        viewBox="0 0 240 144"
        width="240"
        height="144"
        aria-hidden="true"
      >
        <rect class="fill-surface-canvas" x="72" y="12" width="96" height="120" rx="10" />
        <path class="stroke-text-muted" d="M88 34h40" />
        <path class="stroke-border-emphasis [stroke-dasharray:4_5]" d="M88 60h64M88 72h40M88 98h56M88 110h32" />
      </svg>
      <p>{props.text}</p>
    </div>
  );
}

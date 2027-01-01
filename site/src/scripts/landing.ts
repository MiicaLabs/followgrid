const menu = document.querySelector<HTMLElement>('#menu')!;
menu.addEventListener('click', (event) => (event.target as Element).closest('a') && menu.hidePopover());

// A summary entry shows its source with the turns before and after it.
const demo = document.querySelector<HTMLElement>('[data-demo]')!;
const sources = [...demo.querySelectorAll<HTMLButtonElement>('[data-at]')];
const turns = [...demo.querySelectorAll<HTMLElement>('[data-turn]')];
const cursor = demo.querySelector<HTMLElement>('[data-cursor]')!;

for (const source of sources) {
  source.addEventListener('click', () => {
    const at = source.dataset.at!;
    const index = turns.findIndex((turn) => turn.dataset.turn === at);
    const first = Math.min(index - 1, turns.length - 3);
    sources.forEach((other) => other.setAttribute('aria-pressed', String(other === source)));
    turns.forEach((turn, position) => {
      turn.hidden = position < first || position > first + 2;
      turn.classList.toggle('is-source', position === index);
    });
    cursor.style.setProperty('--at', `${(Number(at) / Number(cursor.dataset.duration)) * 100}%`);
  });
}

const command = document.querySelector<HTMLElement>('[data-command]')!;
const copy = document.querySelector<HTMLButtonElement>('[data-copy]')!;
copy.addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText(command.textContent!);
    const [label, done] = copy.children as HTMLCollectionOf<HTMLElement>;
    label!.hidden = true;
    done!.hidden = false;
  } catch {
    // Clipboard access refused: select the command so the reader can copy it.
    getSelection()?.selectAllChildren(command);
  }
});

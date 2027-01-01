import type { JSX } from "@solidjs/web";
import { ICON_BUTTON } from "../components/Button";
import { Icon } from "../components/Icon";
import { t } from "../i18n";
import { modifierKey } from "../rules/system";

interface HeaderProps {
  onSearch: () => void;
  onToggle: () => void;
}

function SearchButton(props: { onSearch: () => void }) {
  return (
    <button
      type="button"
      class={ICON_BUTTON}
      aria-label={t().sidebar.searchEntry}
      title={`${t().sidebar.searchEntry} (${modifierKey()}K)`}
      onClick={props.onSearch}
    >
      <Icon name="search" size={18} />
    </button>
  );
}

function ToggleButton(props: { hidden: boolean; onToggle: () => void }) {
  return (
    <button
      type="button"
      class={`${ICON_BUTTON} sidebar-toggle`}
      aria-label={props.hidden ? t().sidebar.expand : t().sidebar.collapse}
      // A click leaves the focus, and the caret, where it was.
      onMouseDown={(event) => event.preventDefault()}
      onClick={props.onToggle}
    >
      <Icon name={props.hidden ? "text-align-start" : "panel-left"} size={18} />
    </button>
  );
}

/** The top of the sidebar, on the line of the window's lights (y 32). */
export function SidebarHeader(props: HeaderProps) {
  return (
    <div class="flex h-9 flex-none items-center" data-tauri-drag-region>
      {/* A click on the name falls through to the header, which drags the window. */}
      <p class="pointer-events-none mr-auto ml-[max(12px,calc(var(--lights-end)-14px))] text-strong">Followgrid</p>
      <SearchButton onSearch={props.onSearch} />
      <ToggleButton hidden={false} onToggle={props.onToggle} />
    </div>
  );
}

/** The same at the top left of the window while the sidebar is hidden, with the recording controls. It is opaque:
    the page scrolls under it. */
export function HiddenSidebarHeader(props: HeaderProps & { children: JSX.Element }) {
  return (
    <div
      class="sidebar-reveal absolute top-0 left-0 z-4 flex min-h-14 flex-wrap items-center gap-x-3 gap-y-1 bg-surface-canvas pt-3.5 pr-3 pb-1.5 pl-[max(12px,var(--lights-end))] in-data-live:relative"
      data-tauri-drag-region
    >
      <ToggleButton hidden onToggle={props.onToggle} />
      <SearchButton onSearch={props.onSearch} />
      {props.children}
    </div>
  );
}

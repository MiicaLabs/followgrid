import "@ui-sdk/core/web.css";
import "../styles.css";
import "../main/main.css";
import "../popover/popover.css";
import "./gallery.css";
import "./audio-views.css";
import "./forced-states.css";
import { render } from "@solidjs/web";
import { Gallery } from "./Gallery";
import { installTauriMock } from "./tauriMock";

installTauriMock();

render(() => <Gallery />, document.getElementById("root")!);

import "@ui-sdk/core/web.css";
import "../styles.css";
import { render } from "@solidjs/web";
import { Gallery } from "./Gallery";
import { installTauriMock } from "./tauriMock";

installTauriMock();

render(() => <Gallery />, document.getElementById("root")!);

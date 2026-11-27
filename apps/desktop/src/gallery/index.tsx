import "@ui-sdk/core/web.css";
import "../styles.css";
import "../main/main.css";
import "../popover/popover.css";
import "./gallery.css";
import { render } from "@solidjs/web";
import { Gallery } from "./Gallery";

render(() => <Gallery />, document.getElementById("root")!);

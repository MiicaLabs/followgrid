import "@ui-sdk/core/web.css";
import "../styles.css";
import { render } from "@solidjs/web";
import { Popover } from "./Popover";

render(() => <Popover />, document.getElementById("root")!);

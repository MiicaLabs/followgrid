import "@ui-sdk/core/web.css";
import "../styles.css";
import { render } from "@solidjs/web";
import { App } from "./App";
import "../platform";

render(() => <App />, document.getElementById("root")!);

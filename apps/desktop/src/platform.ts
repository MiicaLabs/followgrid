import { platform, version } from "@tauri-apps/plugin-os";
import "./platform.css";

// Runs before the first render so OS-specific surfaces never flash the default look.
const dataset = document.documentElement.dataset;
dataset.os = platform();
// Mica only exists on Windows 11 (build 22000+); older Windows keeps opaque surfaces.
if (platform() === "windows" && Number(version().split(".")[2]) >= 22000) dataset.mica = "";

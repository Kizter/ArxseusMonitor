import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import { Overlay } from "./components/Overlay";
import { inTauri } from "./lib/ipc";
import "./styles.css";

// Jendela overlay game memuat bundle yang sama dengan jendela utama, tetapi
// hanya merender angka ringkas di atas latar transparan.
const isOverlay = inTauri() && getCurrentWindow().label === "overlay";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>{isOverlay ? <Overlay /> : <App />}</React.StrictMode>,
);

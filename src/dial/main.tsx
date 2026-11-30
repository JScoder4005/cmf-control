// Entry for dial.html: dial-control's wheel (?view=hud) and its settings
// (?view=settings), kept apart from the main CMF Control UI so its Tailwind
// styles never touch ours.
import React from "react";
import ReactDOM from "react-dom/client";
import { App } from "./App";
import "./index.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);

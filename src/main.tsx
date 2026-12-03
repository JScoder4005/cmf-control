import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles.css";
import App from "./App";
import { Popup } from "./Popup";

const view = new URLSearchParams(location.search).get("view");
if (view === "popup") document.body.classList.add("popup-body");

createRoot(document.getElementById("root")!).render(<StrictMode>{view === "popup" ? <Popup /> : <App />}</StrictMode>);

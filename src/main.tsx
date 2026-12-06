import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { applyTheme, readStoredTheme } from "./lib/theme";
import "./styles.css";

// Apply the stored theme before first paint to avoid a dark flash.
applyTheme(readStoredTheme());

createRoot(document.getElementById("root") as HTMLElement).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

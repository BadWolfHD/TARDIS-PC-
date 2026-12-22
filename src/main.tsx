import React, { Suspense, lazy } from "react";
import { createRoot } from "react-dom/client";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/shell.css";
import "./styles/components.css";
import "./styles/pages.css";
import { App } from "./App";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { AppProvider } from "./lib/store";
import { installMotionSkip } from "./lib/motion";

installMotionSkip();

// La finestrella dell'indicatore in gioco apre «#/overlay»: niente barra laterale, tutorial, ricerca o avvisi.
const Overlay = lazy(() => import("./pages/Overlay"));
const isOverlay = window.location.hash.startsWith("#/overlay");

createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <ErrorBoundary>
      {isOverlay ? (
        <Suspense fallback={null}>
          <Overlay />
        </Suspense>
      ) : (
        <AppProvider>
          <App />
        </AppProvider>
      )}
    </ErrorBoundary>
  </React.StrictMode>,
);

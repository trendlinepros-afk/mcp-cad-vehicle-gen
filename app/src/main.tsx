import React from "react";
import ReactDOM from "react-dom/client";
import "./errors";
import App from "./App";
import { CrashScreen } from "./Crash";
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <CrashScreen>
      <App />
    </CrashScreen>
  </React.StrictMode>,
);

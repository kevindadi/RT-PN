import React from "react";
import ReactDOM from "react-dom/client";

import App from "./App";
import { I18nProvider } from "./i18n/context";
import "./styles.css";
import "./workbench.css";

interface ErrorBoundaryState {
  error: Error | null;
}

class AppErrorBoundary extends React.Component<{ children: React.ReactNode }, ErrorBoundaryState> {
  state: ErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { error };
  }

  render() {
    if (this.state.error) {
      return (
        <div
          style={{
            minHeight: "100%",
            display: "grid",
            placeItems: "center",
            padding: 24,
            background: "#101419",
            color: "#edf2f8",
            fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif',
          }}
        >
          <div
            style={{
              maxWidth: 640,
              width: "100%",
              padding: 24,
              borderRadius: 12,
              border: "1px solid #2c3744",
              background: "#171d25",
            }}
          >
            <h2 style={{ margin: "0 0 10px", fontSize: 18 }}>RT-PN failed to render</h2>
            <pre
              style={{
                margin: "0 0 16px",
                padding: 12,
                borderRadius: 8,
                background: "#101419",
                color: "#fb7185",
                whiteSpace: "pre-wrap",
                wordBreak: "break-word",
                fontSize: 12.5,
              }}
            >
              {this.state.error.message || String(this.state.error)}
            </pre>
            <button
              type="button"
              onClick={() => window.location.reload()}
              style={{
                padding: "8px 14px",
                borderRadius: 8,
                border: "1px solid #2c3744",
                background: "#1b222c",
                color: "#edf2f8",
                cursor: "pointer",
              }}
            >
              Reload
            </button>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <AppErrorBoundary>
    <I18nProvider>
      <App />
    </I18nProvider>
  </AppErrorBoundary>,
);

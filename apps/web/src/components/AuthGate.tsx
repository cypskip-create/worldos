import { FormEvent, useState } from "react";
import { ShieldCheck } from "lucide-react";
import { worldosApi } from "../api/client";
import type { AuthResponse } from "../types/api";

interface AuthGateProps {
  onAuthenticated: (auth: AuthResponse) => void;
}

export function AuthGate({ onAuthenticated }: AuthGateProps) {
  const [mode, setMode] = useState<"register" | "login">("register");
  const [email, setEmail] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [workspaceName, setWorkspaceName] = useState("WORLDOS Policy Lab");
  const [universeKind, setUniverseKind] = useState("RESEARCH");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setError(null);

    if (mode === "register" && password.length < 10) {
      setError("Password must be at least 10 characters (OWASP ASVS baseline).");
      return;
    }

    setBusy(true);
    try {
      const auth =
        mode === "register"
          ? await worldosApi.register({
              email,
              display_name: displayName,
              password,
              workspace_name: workspaceName,
              universe_kind: universeKind,
            })
          : await worldosApi.login({ email, password });
      onAuthenticated(auth);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Authentication failed");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="auth-container">
      <div className="bracket-frame auth-card" style={{ padding: "1.65rem" }}>
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "flex-start" }}>
          <div>
            <div className="wordmark">WORLDOS</div>
            <div className="muted" style={{ marginTop: 4, fontSize: "0.78rem" }}>
              Understand reality. Explore possibilities. Simulate the consequences.
            </div>
          </div>
          <span className="live-pill">
            <span className="live-dot" />
            V0.1
          </span>
        </div>

        <div className="mode-tabs" role="tablist" aria-label="Authentication mode">
          <button
            type="button"
            role="tab"
            aria-selected={mode === "register"}
            className={`mode-tab ${mode === "register" ? "active" : ""}`}
            onClick={() => {
              setMode("register");
              setError(null);
            }}
          >
            01 Create Workspace
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mode === "login"}
            className={`mode-tab ${mode === "login" ? "active" : ""}`}
            onClick={() => {
              setMode("login");
              setError(null);
            }}
          >
            02 Sign In
          </button>
        </div>

        {error && (
          <div className="alert alert-error" role="alert">
            {error}
          </div>
        )}

        <form onSubmit={handleSubmit} style={{ display: "flex", flexDirection: "column", gap: "0.8rem" }}>
          <div className="field">
            <label htmlFor="auth-email">Email</label>
            <input
              id="auth-email"
              className="input"
              type="email"
              required
              autoComplete="email"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              placeholder="researcher@worldos.org"
            />
          </div>

          {mode === "register" && (
            <>
              <div className="field">
                <label htmlFor="auth-name">Full Name</label>
                <input
                  id="auth-name"
                  className="input"
                  required
                  value={displayName}
                  onChange={(e) => setDisplayName(e.target.value)}
                  placeholder="Dr. Amina Ochieng"
                />
              </div>
              <div className="field">
                <label htmlFor="auth-workspace">Workspace Name</label>
                <input
                  id="auth-workspace"
                  className="input"
                  required
                  value={workspaceName}
                  onChange={(e) => setWorkspaceName(e.target.value)}
                />
              </div>
              <div className="field">
                <label htmlFor="auth-universe">Operating Universe</label>
                <select
                  id="auth-universe"
                  className="input"
                  value={universeKind}
                  onChange={(e) => setUniverseKind(e.target.value)}
                >
                  <option value="RESEARCH">Research Universe (Academic &amp; Scientific)</option>
                  <option value="GOVERNMENT">Government Universe (Policy &amp; Fiscal Lab)</option>
                  <option value="ENTERPRISE">Enterprise Universe (Business Scenarios)</option>
                  <option value="PERSONAL">Personal Universe (Private Decisions)</option>
                </select>
              </div>
            </>
          )}

          <div className="field">
            <label htmlFor="auth-password">Password (10+ characters)</label>
            <input
              id="auth-password"
              className="input"
              type="password"
              required
              minLength={mode === "register" ? 10 : 1}
              autoComplete={mode === "register" ? "new-password" : "current-password"}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="At least 10 characters"
            />
          </div>

          <button type="submit" className="btn btn-primary" disabled={busy}>
            {busy
              ? "Authenticating..."
              : mode === "register"
                ? "Create Isolated Workspace"
                : "Sign In"}
          </button>
        </form>

        <div className="mono muted" style={{ display: "flex", alignItems: "center", gap: "0.45rem", fontSize: "0.7rem" }}>
          <ShieldCheck size={14} />
          POSTGRESQL RLS TENANT ISOLATION · ARGON2ID · OWASP ASVS
        </div>
      </div>
    </div>
  );
}

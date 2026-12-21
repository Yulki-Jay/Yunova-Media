import { StrictMode, useState } from "react";
import { createRoot } from "react-dom/client";
import { QueryClient, QueryClientProvider, useQueryClient } from "@tanstack/react-query";
import { YunovaApi, ApiError } from "./api";
import { Dashboard } from "./Dashboard";
import "./style.css";

const api = new YunovaApi();
const client = new QueryClient();
const tokenKey = "yunova.access-token";

function Login({ onLogin }: { onLogin: (token: string) => void }) {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");

  const submit = async (event: React.FormEvent) => {
    event.preventDefault();
    setError("");
    try {
      const result = await api.login(username, password);
      localStorage.setItem(tokenKey, result.AccessToken);
      onLogin(result.AccessToken);
    } catch (cause) {
      setError(cause instanceof ApiError ? cause.message : "无法连接服务");
    }
  };

  return <main className="shell login"><section className="card">
    <p className="eyebrow">YUNOVA MEDIA</p><h1>你的片库，随时接着看。</h1>
    <p className="muted">登录管理本地片源，扫描完成后从任何设备继续播放。</p>
    <form onSubmit={event => void submit(event)}>
      <label>用户名<input required value={username} onChange={event => setUsername(event.target.value)} autoComplete="username" /></label>
      <label>密码<input required type="password" value={password} onChange={event => setPassword(event.target.value)} autoComplete="current-password" /></label>
      {error && <p className="error" role="alert">{error}</p>}
      <button type="submit">登录 Yunova</button>
    </form>
  </section></main>;
}

function App() {
  const [token, setToken] = useState(() => localStorage.getItem(tokenKey) ?? "");
  const queryClient = useQueryClient();
  const logout = () => {
    queryClient.clear();
    localStorage.removeItem(tokenKey);
    setToken("");
  };
  return token ? <Dashboard key={token} token={token} logout={logout} /> : <Login onLogin={setToken} />;
}

createRoot(document.getElementById("root")!).render(<StrictMode><QueryClientProvider client={client}><App /></QueryClientProvider></StrictMode>);

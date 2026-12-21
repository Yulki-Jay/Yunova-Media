import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { QueryClient, QueryClientProvider, useQuery, useQueryClient } from "@tanstack/react-query";
import { YunovaApi, ApiError, type Source } from "./api";
import "./style.css";

const api = new YunovaApi();
const client = new QueryClient();
const tokenKey = "yunova.access-token";

function Login({ onLogin }: { onLogin: (token: string) => void }) {
  const [username, setUsername] = useState(""); const [password, setPassword] = useState(""); const [error, setError] = useState("");
  return <main className="shell login"><section className="card"><p className="eyebrow">YUNOVA MEDIA</p><h1>你的片库，随时接着看。</h1><p className="muted">登录管理本地片源，扫描完成后从任何设备继续播放。</p><form onSubmit={async event => { event.preventDefault(); setError(""); try { const result = await api.login(username, password); localStorage.setItem(tokenKey, result.AccessToken); onLogin(result.AccessToken); } catch (cause) { setError(cause instanceof ApiError ? cause.message : "无法连接服务"); } }}><label>用户名<input required value={username} onChange={event => setUsername(event.target.value)} autoComplete="username" /></label><label>密码<input required type="password" value={password} onChange={event => setPassword(event.target.value)} autoComplete="current-password" /></label>{error && <p className="error">{error}</p>}<button type="submit">登录 Yunova</button></form></section></main>;
}
function Dashboard({ token, logout }: { token: string; logout: () => void }) {
  const [root, setRoot] = useState(""); const query = useQuery({ queryKey: ["sources", token], queryFn: () => api.sources(token) }); const queryClient = useQueryClient();
  const add = async (event: React.FormEvent) => { event.preventDefault(); await api.addSource(token, root); setRoot(""); await queryClient.invalidateQueries({ queryKey: ["sources", token] }); };
  const [search, setSearch] = useState(""); const items = useQuery({ queryKey: ["items", token, search], queryFn: () => api.items(token, search) });
  return <main className="shell"><header><div><p className="eyebrow">YUNOVA MEDIA / 管理台</p><h1>片源控制台</h1></div><button className="ghost" onClick={logout}>退出</button></header><section className="grid"><article className="card"><h2>添加本地片源</h2><p className="muted">服务端路径必须是本机绝对目录，Yunova 不会读取或上传凭据。</p><form onSubmit={add} className="inline"><input required value={root} onChange={event => setRoot(event.target.value)} placeholder="/srv/media" /><button type="submit">添加</button></form></article><article className="card"><h2>片源状态</h2>{query.isLoading && <p className="muted">加载中…</p>}{query.error && <p className="error">无法加载片源，请重试。</p>}{query.data?.map((source: Source) => <SourceRow key={source.Id} token={token} source={source} />)}{query.data?.length === 0 && <p className="muted">还没有片源。</p>}</article></section><section className="card catalog"><div className="catalog-head"><div><p className="eyebrow">LIBRARY</p><h2>片库预览</h2></div><input value={search} onChange={event => setSearch(event.target.value)} placeholder="搜索片名…" /></div>{items.isLoading && <p className="muted">加载中…</p>}{items.error && <p className="error">片库暂时不可用。</p>}<div className="items">{items.data?.Items.map(item => <div className="item" key={item.Id}><strong>{item.Title}</strong><span>{item.MediaType}</span></div>)}</div>{items.data?.Items.length === 0 && <p className="muted">暂无可见条目。</p>}</section></main>;
}
function SourceRow({ token, source }: { token: string; source: Source }) { const [scanning, setScanning] = useState(false); const scans = useQuery({ queryKey: ["scan", token, source.Id], queryFn: () => api.scanStatus(token, source.Id), refetchInterval: scanning ? 1000 : false }); return <div className="source"><div><strong>{source.RootPath}</strong><span>{source.Status}</span></div><button onClick={async () => { setScanning(true); await api.startScan(token, source.Id); await scans.refetch(); }}>扫描</button>{scans.data?.[0] && <small>最近任务：{scans.data[0].Status} · {scans.data[0].FilesSeen} 个文件</small>}</div>; }
function App() { const [token, setToken] = useState(() => localStorage.getItem(tokenKey) ?? ""); useEffect(() => { if (!token) localStorage.removeItem(tokenKey); }, [token]); return token ? <Dashboard token={token} logout={() => setToken("")} /> : <Login onLogin={setToken} />; }
createRoot(document.getElementById("root")!).render(<StrictMode><QueryClientProvider client={client}><App /></QueryClientProvider></StrictMode>);

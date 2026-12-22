import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { ApiError, YunovaApi, type MediaItem, type Source } from "./api";
import { Player } from "./player";

const api = new YunovaApi();
const PAGE_SIZE = 50;

type Props = { token: string; logout: () => void };

export function Dashboard({ token, logout }: Props) {
  const [root, setRoot] = useState("");
  const [selectedItemId, setSelectedItemId] = useState<string | null>(null);
  const [selectedPlayback, setSelectedPlayback] = useState<{ item: MediaItem; versionId: string } | null>(null);
  const [search, setSearch] = useState("");
  const [page, setPage] = useState(0);
  const [sourceError, setSourceError] = useState("");
  const [addingSource, setAddingSource] = useState(false);
  const [collectionName, setCollectionName] = useState("");
  const [collectionTitleExclusion, setCollectionTitleExclusion] = useState("");
  const [collectionUnwatched, setCollectionUnwatched] = useState(true);
  const [collectionMinYear, setCollectionMinYear] = useState("");
  const [collectionMinRating, setCollectionMinRating] = useState("");
  const [collectionHdr, setCollectionHdr] = useState(false);
  const [collectionCountries, setCollectionCountries] = useState("");
  const [editingCollectionId, setEditingCollectionId] = useState<string | null>(null);
  const [collectionError, setCollectionError] = useState("");
  const [metadataTitle, setMetadataTitle] = useState("");
  const [metadataYear, setMetadataYear] = useState("");
  const [metadataRating, setMetadataRating] = useState("");
  const [metadataGenres, setMetadataGenres] = useState("");
  const [metadataActors, setMetadataActors] = useState("");
  const [metadataLocked, setMetadataLocked] = useState(false);
  const [metadataSaving, setMetadataSaving] = useState(false);
  const [metadataError, setMetadataError] = useState("");
  const collections = useQuery({ queryKey: ["collections", token], queryFn: () => api.collections(token) });
  const sources = useQuery({ queryKey: ["sources", token], queryFn: () => api.sources(token) });
  const queryClient = useQueryClient();

  const addSource = async (event: React.FormEvent) => {
    event.preventDefault();
    setSourceError("");
    setAddingSource(true);
    try {
      await api.addSource(token, root);
      setRoot("");
      await queryClient.invalidateQueries({ queryKey: ["sources", token] });
    } catch (cause) {
      setSourceError(cause instanceof ApiError ? cause.message : "添加片源失败，请确认服务端路径可访问。");
    } finally {
      setAddingSource(false);
    }
  };

  const items = useQuery({
    queryKey: ["items", token, search, page],
    queryFn: () => api.items(token, search, page * PAGE_SIZE, PAGE_SIZE),
  });
  const rows = items.data?.Items ?? [];
  const detail = useQuery({
    queryKey: ["item", token, selectedItemId],
    queryFn: () => api.item(token, selectedItemId!),
    enabled: selectedItemId !== null,
  });
  const selectedItem = detail.data?.Item;
  useEffect(() => {
    if (!detail.data) return;
    setMetadataTitle(detail.data.Item.Title);
    setMetadataYear(typeof detail.data.Item.ReleaseYear === "number" ? String(detail.data.Item.ReleaseYear) : "");
    setMetadataRating(typeof detail.data.Item.CommunityRating === "number" ? String(detail.data.Item.CommunityRating) : "");
    setMetadataGenres(Array.isArray(detail.data.Item.Genres) ? detail.data.Item.Genres.join(", ") : "");
    setMetadataActors(Array.isArray(detail.data.Item.ActorNames) ? detail.data.Item.ActorNames.join(", ") : "");
    setMetadataLocked(detail.data.Item.MetadataLocked === true);
  }, [detail.data]);
  const videoVersions = (detail.data?.Versions ?? []).filter(version => version.FileKind === "video");
  const playableVersions = videoVersions.filter(version => version.Status === "available");
  const total = items.data?.TotalRecordCount ?? 0;
  const pages = Math.max(1, Math.ceil(total / PAGE_SIZE));

  useEffect(() => {
    if (items.data && page >= pages) setPage(Math.max(0, pages - 1));
  }, [items.data, page, pages]);

  return (
    <main className="shell">
      <header>
        <div><p className="eyebrow">YUNOVA MEDIA / 管理台</p><h1>片源控制台</h1></div>
        <button className="ghost" onClick={logout}>退出</button>
      </header>
      <section className="grid">
        <article className="card">
          <h2>添加本地片源</h2>
          <p className="muted">服务端路径必须是本机绝对目录，Yunova 不会读取或上传凭据。</p>
          <form onSubmit={event => void addSource(event)} className="inline">
            <input required value={root} onChange={event => setRoot(event.target.value)} placeholder="/srv/media" aria-label="服务端本地媒体目录" />
            <button type="submit" disabled={addingSource}>{addingSource ? "添加中…" : "添加"}</button>
          </form>
          {sourceError && <p className="error" role="alert">{sourceError}</p>}
        </article>
        <article className="card">
          <h2>片源状态</h2>
          {sources.isLoading && <p className="muted">加载中…</p>}
          {sources.error && <p className="error" role="alert">
            {sources.error instanceof ApiError && sources.error.status === 401 ? "登录已过期，请重新登录。" : "无法加载片源，请重试。"}
            <button className="ghost" onClick={() => void sources.refetch()}>重试</button>
          </p>}
          {sources.data?.map(source => <SourceRow key={source.Id} token={token} source={source} />)}
          {sources.data?.length === 0 && <p className="muted">还没有片源。</p>}
        </article>
      </section>
      <section className="card collections">
        <div className="catalog-head"><div><p className="eyebrow">SMART COLLECTIONS</p><h2>动态栏目</h2></div><span className="muted">M3</span></div>
        <form className="collection-form" onSubmit={async event => { event.preventDefault(); setCollectionError(""); const definition: Record<string, unknown> = { unwatchedOnly: collectionUnwatched, hdr: collectionHdr, ...(collectionTitleExclusion ? { excludeTitle: collectionTitleExclusion } : {}), ...(collectionMinYear ? { minYear: Number(collectionMinYear) } : {}), ...(collectionMinRating ? { minRating: Number(collectionMinRating) } : {}), ...(collectionCountries ? { countries: collectionCountries.split(",").map(value => value.trim()).filter(Boolean) } : {}) }; try { if (editingCollectionId) await api.updateCollection(token, editingCollectionId, collectionName, definition); else await api.createCollection(token, collectionName, definition); setCollectionName(""); setCollectionTitleExclusion(""); setCollectionMinYear(""); setCollectionMinRating(""); setCollectionCountries(""); setCollectionHdr(false); setEditingCollectionId(null); await queryClient.invalidateQueries({ queryKey: ["collections", token] }); } catch (cause) { setCollectionError(cause instanceof ApiError ? cause.message : "保存动态栏目失败"); } }}>
          <input required value={collectionName} onChange={event => setCollectionName(event.target.value)} placeholder="栏目名称" aria-label="动态栏目名称" />
          <input value={collectionTitleExclusion} onChange={event => setCollectionTitleExclusion(event.target.value)} placeholder="排除标题（可选）" aria-label="排除标题" />
          <input value={collectionMinYear} onChange={event => setCollectionMinYear(event.target.value)} inputMode="numeric" placeholder="起始年份" aria-label="起始年份" />
          <input value={collectionMinRating} onChange={event => setCollectionMinRating(event.target.value)} inputMode="decimal" placeholder="最低评分" aria-label="最低评分" />
          <input value={collectionCountries} onChange={event => setCollectionCountries(event.target.value)} placeholder="国家（逗号分隔）" aria-label="国家" />
          <label className="check"><input type="checkbox" checked={collectionUnwatched} onChange={event => setCollectionUnwatched(event.target.checked)} />只显示未看完</label>
          <label className="check"><input type="checkbox" checked={collectionHdr} onChange={event => setCollectionHdr(event.target.checked)} />仅 HDR</label>
          <button type="submit">{editingCollectionId ? "更新栏目" : "保存栏目"}</button>
          {editingCollectionId && <button type="button" className="ghost" onClick={() => { setEditingCollectionId(null); setCollectionName(""); }}>取消编辑</button>}
        </form>
        {collectionError && <p className="error" role="alert">{collectionError}</p>}
        {collections.isLoading && <p className="muted">加载栏目…</p>}
        {collections.error && <p className="error" role="alert">无法加载动态栏目。<button className="ghost" onClick={() => void collections.refetch()}>重试</button></p>}
        <div className="collection-list">{(collections.data ?? []).map(collection => <div className="collection-row" key={collection.Id}><strong>{collection.Name}</strong><small>{collection.Definition.unwatchedOnly ? "未看完" : "全部"}{typeof collection.Definition.excludeTitle === "string" ? ` · 排除 ${collection.Definition.excludeTitle}` : ""}</small><button className="ghost" onClick={() => { setEditingCollectionId(collection.Id); setCollectionName(collection.Name); setCollectionTitleExclusion(typeof collection.Definition.excludeTitle === "string" ? collection.Definition.excludeTitle : ""); setCollectionUnwatched(collection.Definition.unwatchedOnly === true); setCollectionHdr(collection.Definition.hdr === true); setCollectionMinYear(typeof collection.Definition.minYear === "number" ? String(collection.Definition.minYear) : ""); setCollectionMinRating(typeof collection.Definition.minRating === "number" ? String(collection.Definition.minRating) : ""); setCollectionCountries(Array.isArray(collection.Definition.countries) ? collection.Definition.countries.join(",") : ""); }}>编辑</button><button className="ghost" onClick={async () => { await api.deleteCollection(token, collection.Id); await queryClient.invalidateQueries({ queryKey: ["collections", token] }); }}>删除</button></div>)}</div>
      </section>
      <section className="card catalog">
        <div className="catalog-head">
          <div><p className="eyebrow">LIBRARY</p><h2>片库预览</h2></div>
          <input value={search} onChange={event => { setSearch(event.target.value); setPage(0); }} placeholder="搜索片名…" aria-label="搜索片名" />
        </div>
        {items.isLoading && <p className="muted">加载中…</p>}
        {items.isFetching && !items.isLoading && <p className="muted" aria-live="polite">正在更新片库…</p>}
        {items.error && <p className="error" role="alert">
          {items.error instanceof ApiError && items.error.status === 401 ? "登录已过期，请重新登录。" : "片库暂时不可用。"}
          <button className="ghost" onClick={() => void items.refetch()}>重试</button>
        </p>}
        <div className="items">
          {rows.map(item => <button className="item" key={item.Id} onClick={() => setSelectedItemId(item.Id)}>
            <strong>{item.Title}</strong><span>{item.MediaType}</span><small>播放</small>
          </button>)}
        </div>
        {items.isFetching && !items.isLoading && rows.length > 0 && <p className="muted">显示上一页结果，正在加载新页。</p>}
        {!items.isLoading && !items.isFetching && rows.length === 0 && <p className="muted">暂无可见条目。</p>}
        <nav className="pagination" aria-label="片库分页">
          <span>第 {Math.min(page + 1, pages)} / {pages} 页 · 共 {total} 部</span>
          <div>
            <button className="ghost" disabled={page === 0 || items.isFetching} onClick={() => setPage(value => Math.max(0, value - 1))}>上一页</button>
            <button className="ghost" disabled={page + 1 >= pages || items.isFetching} onClick={() => setPage(value => Math.min(pages - 1, value + 1))}>下一页</button>
          </div>
        </nav>
      </section>
      {selectedItemId && <section className="card detail" role="dialog" aria-labelledby="detail-title">
        <header><div><p className="eyebrow">MEDIA DETAILS</p><h2 id="detail-title">{selectedItem?.Title ?? "作品详情"}</h2></div><button className="ghost" onClick={() => setSelectedItemId(null)}>关闭</button></header>
        {detail.isLoading && <p className="muted">正在加载作品与版本…</p>}
        {detail.error && <p className="error" role="alert">无法加载作品详情。<button className="ghost" onClick={() => void detail.refetch()}>重试</button></p>}
        {selectedItem && detail.data && <>
          {selectedItem.PosterUrl && <img className="metadata-poster" src={selectedItem.PosterUrl} alt={`${selectedItem.Title} 海报`} loading="lazy" />}
          {selectedItem.BackdropUrl && <img className="metadata-backdrop" src={selectedItem.BackdropUrl} alt="" loading="lazy" />}
          {selectedItem.Overview && <p className="overview">{selectedItem.Overview}</p>}
          <p className="muted">{selectedItem.MediaType} · {selectedItem.ReleaseYear ?? "年份未知"} · {selectedItem.CommunityRating ?? "暂无评分"} · {detail.data.Versions.filter(version => version.FileKind === "video").length} 个视频版本</p>
          <form className="collection-form" onSubmit={async event => { event.preventDefault(); setMetadataError(""); setMetadataSaving(true); try { await api.updateItemMetadata(token, selectedItemId!, { Title: metadataTitle, ReleaseYear: metadataYear ? Number(metadataYear) : null, CommunityRating: metadataRating ? Number(metadataRating) : null, Genres: metadataGenres.split(",").map(value => value.trim()).filter(Boolean), ActorNames: metadataActors.split(",").map(value => value.trim()).filter(Boolean), Locked: metadataLocked }); await queryClient.invalidateQueries({ queryKey: ["item", token, selectedItemId] }); } catch (cause) { setMetadataError(cause instanceof ApiError ? cause.message : "保存元数据失败"); } finally { setMetadataSaving(false); } }}>
            <input aria-label="作品标题" value={metadataTitle} onChange={event => setMetadataTitle(event.target.value)} />
            <input aria-label="上映年份" inputMode="numeric" value={metadataYear} onChange={event => setMetadataYear(event.target.value)} placeholder="年份" />
            <input aria-label="社区评分" inputMode="decimal" value={metadataRating} onChange={event => setMetadataRating(event.target.value)} placeholder="评分" />
            <input aria-label="类型" value={metadataGenres} onChange={event => setMetadataGenres(event.target.value)} placeholder="类型，逗号分隔" />
            <input aria-label="演员" value={metadataActors} onChange={event => setMetadataActors(event.target.value)} placeholder="演员，逗号分隔" />
            <label className="check"><input type="checkbox" checked={metadataLocked} onChange={event => setMetadataLocked(event.target.checked)} />锁定元数据</label>
            <button type="submit" disabled={metadataSaving}>{metadataSaving ? "保存中…" : "保存元数据"}</button>
          </form>
          {metadataError && <p className="error" role="alert">{metadataError}</p>}
          <button type="button" className="ghost" onClick={async () => { setMetadataError(""); try { await api.refreshItemMetadata(token, selectedItemId!); setMetadataError("已排入元数据匹配任务；未找到唯一精确候选时不会自动覆盖现有值。"); } catch (cause) { setMetadataError(cause instanceof ApiError ? cause.message : "无法启动元数据匹配"); } }}>重新匹配 TMDB 元数据</button>
          {playableVersions.length === 0 && <p className="muted">没有可播放的视频版本。</p>}
          <div className="versions">{videoVersions.map(version => <button key={version.Id} className="version" onClick={() => { if (version.Status !== "available") return; setSelectedItemId(null); setSelectedPlayback({ item: { ...selectedItem, VersionId: version.Id, FileKind: version.FileKind, VersionStatus: version.Status, ProbeStatus: version.ProbeStatus }, versionId: version.Id }); }} disabled={version.Status !== "available"}>
            <strong>{version.RelativePath}</strong><span>{formatBytes(version.SizeBytes)} · {version.Status === "missing" ? "源文件缺失" : `探测：${version.ProbeStatus}`}</span><small>{version.Status === "available" ? "播放此版本" : "暂不可播放"}</small>
          </button>)}</div>
          {detail.data.Versions.some(version => version.FileKind === "subtitle") && <p className="muted">检测到 {detail.data.Versions.filter(version => version.FileKind === "subtitle" && version.Status === "available").length} 个可用外挂字幕；浏览器字幕选择尚未接入。</p>}
        </>}
      </section>}
      {selectedPlayback && <Player key={`${selectedPlayback.item.Id}:${selectedPlayback.versionId}`} token={token} item={selectedPlayback.item} versionId={selectedPlayback.versionId} onClose={() => setSelectedPlayback(null)} />}
    </main>
  );
}

function SourceRow({ token, source }: { token: string; source: Source }) {
  const [scanning, setScanning] = useState(false);
  const [activeScanId, setActiveScanId] = useState("");
  const [scanError, setScanError] = useState("");
  const scans = useQuery({ queryKey: ["scan", token, source.Id], queryFn: () => api.scanStatus(token, source.Id), refetchInterval: scanning ? 1000 : false });
  const latest = scans.data?.[0];
  const activeScan = scans.data?.find(run => run.Id === activeScanId);

  useEffect(() => {
    if (scanning && scans.isError) {
      setScanning(false);
      setScanError("扫描状态读取失败，请手动重试。");
    } else if (scanning && activeScan && activeScan.Status !== "running" && activeScan.Status !== "queued" && activeScan.TaskStatus !== "queued" && activeScan.TaskStatus !== "running") {
      setScanning(false);
    }
  }, [scanning, scans.isError, activeScan]);

  const startScan = async () => {
    setScanError("");
    setScanning(true);
    setActiveScanId("");
    try {
      const accepted = await api.startScan(token, source.Id);
      setActiveScanId(accepted.ScanId);
      await scans.refetch();
    } catch (cause) {
      setScanning(false);
      setScanError(cause instanceof ApiError ? cause.message : "无法启动扫描，请重试。");
    }
  };

  return <div className="source">
    <div><strong>{source.RootPath}</strong><span>{source.Status}</span></div>
    <button disabled={scanning} onClick={() => void startScan()}>{scanning ? "扫描中…" : "扫描"}</button>
    {scanError && <small className="error" role="alert">{scanError}</small>}
    {latest && <small>最近任务：{latest.TaskStatus ?? latest.Status} · {latest.FilesSeen} 个文件</small>}
  </div>;
}

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "大小未知";
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KiB", "MiB", "GiB", "TiB"];
  let value = bytes; let index = -1;
  do { value /= 1024; index += 1; } while (value >= 1024 && index < units.length - 1);
  return `${value.toFixed(value >= 10 ? 0 : 1)} ${units[index]}`;
}

export type Source = { Id: string; RootPath: string; CanonicalRoot: string; Status: string };
export type ScanStatus = { Id: string; SourceId: string; Generation: number; Status: string; FilesSeen: number; FilesChanged: number; FilesMissing: number; TaskStatus?: string; Attempts?: number; LastError?: string | null };
export type MediaItem = { Id: string; Title: string; MediaType: string; VersionId: string; FileKind: string; VersionStatus: string; ProbeStatus: string };
export type ItemPage = { Items: MediaItem[]; TotalRecordCount: number; StartIndex: number };
export type MediaCollection = { Id: string; Name: string; Definition: Record<string, unknown>; CreatedAt?: string; UpdatedAt?: string };
export type MediaVersion = {
  Id: string;
  ItemId: string | null;
  SourceId: string;
  RelativePath: string;
  FileKind: "video" | "subtitle";
  SizeBytes: number;
  MtimeNs: number;
  Status: "available" | "missing";
  ProbeStatus: "pending" | "available" | "unavailable" | "failed";
};
export type ItemDetail = {
  Item: Pick<MediaItem, "Id" | "Title" | "MediaType"> & { CreatedAt?: string; UpdatedAt?: string; ReleaseYear?: number | null; CommunityRating?: number | null; Genres?: string[]; ActorNames?: string[]; PosterUrl?: string | null; BackdropUrl?: string | null; MetadataLocked?: boolean };
  Versions: MediaVersion[];
};
export type PlaybackSession = { id: string; itemId: string; versionId: string; state: string; positionMs: number; durationMs: number; sequence: number };
export type CreatedPlaybackSession = PlaybackSession & { streamToken: string };

export class ApiError extends Error { constructor(readonly status: number, message: string) { super(message); } }
export class YunovaApi {
  constructor(private readonly base = "") {}
  private async request<T>(path: string, init: RequestInit = {}): Promise<T> {
    const response = await fetch(`${this.base}${path}`, { ...init, headers: { "Content-Type": "application/json", ...(init.headers ?? {}) } });
    if (!response.ok && response.status !== 204) throw new ApiError(response.status, response.status === 401 ? "登录已过期" : `请求失败 (${response.status})`);
    return response.status === 204 ? (undefined as T) : (await response.json() as T);
  }
  login(username: string, password: string) {
    const deviceId = localStorage.getItem("yunova.device-id") ?? crypto.randomUUID();
    localStorage.setItem("yunova.device-id", deviceId);
    const metadata = `Client=Yunova Web, Device=Browser, DeviceId=${deviceId}, Version=0.1.0`;
    return this.request<{ AccessToken: string; User: { Id: string; Name: string } }>("/Users/AuthenticateByName", {
      method: "POST",
      headers: { "X-Emby-Authorization": `MediaBrowser ${metadata}` },
      body: JSON.stringify({ Username: username, Pw: password }),
    });
  }
  sources(token: string) { return this.request<Source[]>("/api/v1/media/sources", { headers: { "X-Emby-Token": token } }); }
  addSource(token: string, rootPath: string) { return this.request<Source>("/api/v1/media/sources", { method: "POST", headers: { "X-Emby-Token": token }, body: JSON.stringify({ RootPath: rootPath }) }); }
  startScan(token: string, sourceId: string) { return this.request<{ ScanId: string; TaskId: string; Status: string }>(`/api/v1/media/sources/${sourceId}/scan`, { method: "POST", headers: { "X-Emby-Token": token } }); }
  scanStatus(token: string, sourceId: string) { return this.request<ScanStatus[]>(`/api/v1/media/sources/${sourceId}/scan-status`, { headers: { "X-Emby-Token": token } }); }
  collections(token: string) { return this.request<MediaCollection[]>("/api/v1/media/collections", { headers: { "X-Emby-Token": token } }); }
  createCollection(token: string, name: string, definition: Record<string, unknown>) {
    return this.request<MediaCollection>("/api/v1/media/collections", { method: "POST", headers: { "X-Emby-Token": token }, body: JSON.stringify({ Name: name, Definition: definition }) });
  }
  updateCollection(token: string, id: string, name: string, definition: Record<string, unknown>) { return this.request<MediaCollection>(`/api/v1/media/collections/${encodeURIComponent(id)}`, { method: "PUT", headers: { "X-Emby-Token": token }, body: JSON.stringify({ Name: name, Definition: definition }) }); }
  deleteCollection(token: string, id: string) { return this.request<void>(`/api/v1/media/collections/${encodeURIComponent(id)}`, { method: "DELETE", headers: { "X-Emby-Token": token } }); }
  collectionItems(token: string, id: string, startIndex = 0, limit = 50) {
    const params = new URLSearchParams({ StartIndex: String(Math.max(0, Math.floor(startIndex))), Limit: String(Math.max(1, Math.min(100, Math.floor(limit)))) });
    return this.request<ItemPage>(`/api/v1/media/collections/${encodeURIComponent(id)}/items?${params}`, { headers: { "X-Emby-Token": token } });
  }
  item(token: string, itemId: string) {
    return this.request<ItemDetail>(`/api/v1/media/items/${encodeURIComponent(itemId)}`, { headers: { "X-Emby-Token": token } });
  }
  updateItemMetadata(token: string, itemId: string, metadata: Record<string, unknown>) {
    return this.request<ItemDetail>(`/api/v1/media/items/${encodeURIComponent(itemId)}`, { method: "PUT", headers: { "X-Emby-Token": token }, body: JSON.stringify(metadata) });
  }
  refreshItemMetadata(token: string, itemId: string) { return this.request<{ ItemId: string; TaskId: string; Status: string }>(`/api/v1/media/items/${encodeURIComponent(itemId)}/metadata/refresh`, { method: "POST", headers: { "X-Emby-Token": token } }); }
  items(token: string, search = "", startIndex = 0, limit = 50) {
    const params = new URLSearchParams({
      Limit: String(Math.max(1, Math.min(100, Math.floor(limit)))),
      StartIndex: String(Math.max(0, Math.floor(startIndex))),
    });
    if (search) params.set("SearchTerm", search);
    return this.request<ItemPage>(`/api/v1/media/items?${params}`, { headers: { "X-Emby-Token": token } });
  }
  startPlayback(token: string, itemId: string, versionId: string, durationMs = 0) { return this.request<CreatedPlaybackSession>("/api/v1/playback/sessions", { method: "POST", headers: { "X-Emby-Token": token }, body: JSON.stringify({ itemId, versionId, durationMs }) }); }
  renewStream(token: string, versionId: string) { return this.request<{ streamToken: string }>(`/api/v1/playback/items/${versionId}/stream-token`, { method: "POST", headers: { "X-Emby-Token": token } }); }
  playbackInfo(token: string, itemId: string, versionId: string) { return this.request<{ MediaSourceId: string; RunTimeTicks: number }>(`/api/v1/playback/items/${itemId}?versionId=${encodeURIComponent(versionId)}`, { headers: { "X-Emby-Token": token } }); }
  reportPlayback(token: string, sessionId: string, positionMs: number, sequence: number, state: string, durationMs?: number) { return this.request<PlaybackSession>(`/api/v1/playback/sessions/${sessionId}/progress`, { method: "POST", headers: { "X-Emby-Token": token }, body: JSON.stringify({ sessionId, positionMs, sequence, state, durationMs }) }); }
  async progress(token: string, itemId: string) {
    return (await this.request<{ itemId: string; versionId: string; positionMs: number; durationMs: number; sequence: number; completed: boolean } | null>(
      `/api/v1/playback/progress/${itemId}`,
      { headers: { "X-Emby-Token": token } },
    )) ?? null;
  }
  stopPlayback(token: string, sessionId: string) { return this.request<void>(`/api/v1/playback/sessions/${sessionId}`, { method: "POST", headers: { "X-Emby-Token": token } }); }
  streamUrl(versionId: string, streamToken: string) { return `${this.base}/api/v1/playback/stream/${versionId}?streamToken=${encodeURIComponent(streamToken)}`; }
}

import { useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ApiError, YunovaApi, type MediaItem, type PlaybackSession } from "./api";

const api = new YunovaApi();

export function Player({ token, item, versionId, onClose }: { token: string; item: MediaItem; versionId: string; onClose: () => void }) {
  const video = useRef<HTMLVideoElement>(null);
  const sequence = useRef(0);
  const session = useRef<PlaybackSession | null>(null);
  const resumeApplied = useRef(false);
  const [activeSession, setActiveSession] = useState<PlaybackSession | null>(null);
  const [readyToCreate, setReadyToCreate] = useState(false);
  const [streamToken, setStreamToken] = useState("");
  const [message, setMessage] = useState("");
  const cache = useQueryClient();
  const resume = useQuery({ queryKey: ["progress", token, item.Id], queryFn: () => api.progress(token, item.Id) });
  const create = useMutation({
    mutationFn: () => api.startPlayback(token, item.Id, versionId, resume.data?.durationMs ?? 0),
    onSuccess: value => { session.current = value; setActiveSession(value); sequence.current = value.sequence; setStreamToken(value.streamToken); },
    onError: () => setMessage("无法建立播放会话。"),
  });
  const send = async (state: string) => {
    const current = session.current; const element = video.current;
    if (!current || !element) return;
    const next = ++sequence.current;
    try {
      await api.reportPlayback(token, current.id, Math.floor(element.currentTime * 1000), next, state, Math.floor((element.duration || 0) * 1000));
      await cache.invalidateQueries({ queryKey: ["progress", token, item.Id] });
    } catch (error) {
      if (error instanceof ApiError && error.status === 429) setMessage("检测到旧播放进度，已保留服务器较新的位置。");
      else setMessage("进度同步暂时失败，播放仍可继续。");
    }
  };
  useEffect(() => {
    if (!resume.isFetched || resume.error || session.current || create.isPending || readyToCreate) return;
    create.mutate();
  }, [item.Id, versionId, resume.isFetched, resume.error, readyToCreate]);
  useEffect(() => {
    if (!session.current) return;
    const refresh = window.setInterval(async () => {
      if (!session.current) return;
      try { const renewed = await api.renewStream(token, versionId); setStreamToken(renewed.streamToken); }
      catch { setMessage("播放授权已过期，请重新打开播放。"); }
    }, 5 * 60 * 1000);
    return () => { window.clearInterval(refresh); const current = session.current; if (current) void api.stopPlayback(token, current.id).catch(() => undefined); };
  }, [token, versionId, activeSession]);
  return <section className="player card"><header><div><p className="eyebrow">NOW PLAYING</p><h2>{item.Title}</h2></div><button className="ghost" onClick={() => { void send("stopped"); onClose(); }}>关闭</button></header>
    {resume.isLoading && <p className="muted">正在读取续播位置…</p>}
    {resume.error && <p className="error">无法读取续播记录。<button className="ghost" onClick={() => { setReadyToCreate(false); void resume.refetch(); }}>重试</button><button onClick={() => setReadyToCreate(true)}>从头开始</button></p>}
    {message && <p className="error" role="status">{message}</p>}
    <video ref={video} controls playsInline preload="metadata" src={streamToken ? api.streamUrl(versionId, streamToken) : undefined}
      onLoadedMetadata={() => { if (!resumeApplied.current && resume.data && video.current) { resumeApplied.current = true; video.current.currentTime = resume.data.positionMs / 1000; } }}
      onPlay={() => void send("playing")} onPause={() => void send("paused")} onEnded={() => void send("ended")} onSeeked={() => void send(video.current?.paused ? "paused" : "playing")} />
    <p className="muted">本地 HTTP Range 直放；容器、编码和字幕兼容能力以实际浏览器验证为准。</p>
  </section>;
}

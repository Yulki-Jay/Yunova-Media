import { useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ApiError, YunovaApi, type MediaItem, type PlaybackSession } from "./api";

const api = new YunovaApi();

export function Player({ token, item, versionId, onClose }: { token: string; item: MediaItem; versionId: string; onClose: () => void }) {
  const video = useRef<HTMLVideoElement>(null);
  const sequence = useRef(0);
  const session = useRef<PlaybackSession | null>(null);
  const [message, setMessage] = useState("");
  const cache = useQueryClient();
  const resume = useQuery({ queryKey: ["progress", token, item.Id], queryFn: () => api.progress(token, item.Id) });
  const create = useMutation({
    mutationFn: () => api.startPlayback(token, item.Id, versionId, resume.data?.durationMs ?? 0),
    onSuccess: value => { session.current = value; sequence.current = value.sequence; if (video.current && resume.data) video.current.currentTime = resume.data.positionMs / 1000; },
    onError: () => setMessage("无法建立播放会话。"),
  });
  const send = async (state: string) => {
    const current = session.current; const element = video.current;
    if (!current || !element) return;
    const next = ++sequence.current;
    try {
      await api.reportPlayback(token, current.id, Math.floor(element.currentTime * 1000), next, state);
      await cache.invalidateQueries({ queryKey: ["progress", token, item.Id] });
    } catch (error) {
      if (error instanceof ApiError && error.status === 429) setMessage("检测到旧播放进度，已保留服务器较新的位置。");
      else setMessage("进度同步暂时失败，播放仍可继续。");
    }
  };
  useEffect(() => {
    if (!resume.isLoading) {
      create.mutate();
    }
  }, [item.Id, versionId]);
  useEffect(() => () => { const current = session.current; if (current) void api.stopPlayback(token, current.id).catch(() => undefined); }, [token]);
  return <section className="player card"><header><div><p className="eyebrow">NOW PLAYING</p><h2>{item.Title}</h2></div><button className="ghost" onClick={() => { void send("stopped"); onClose(); }}>关闭</button></header>
    {resume.isLoading && <p className="muted">正在读取续播位置…</p>}
    {resume.error && <p className="error">无法读取续播记录。</p>}
    {message && <p className="error" role="status">{message}</p>}
    <video ref={video} controls playsInline preload="metadata" src={api.streamUrl(versionId)}
      onPlay={() => void send("playing")} onPause={() => void send("paused")} onEnded={() => void send("ended")} onSeeked={() => void send("playing")} />
    <p className="muted">本地 HTTP Range 直放；容器、编码和字幕兼容能力以实际浏览器验证为准。</p>
  </section>;
}

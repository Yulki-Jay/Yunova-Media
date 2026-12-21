import { useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ApiError, YunovaApi, type MediaItem, type PlaybackSession } from "./api";

const api = new YunovaApi();

export function Player({ token, item, versionId, onClose }: { token: string; item: MediaItem; versionId: string; onClose: () => void }) {
  const video = useRef<HTMLVideoElement>(null);
  const sequence = useRef(0);
  const serial = useRef(Promise.resolve());
  const session = useRef<PlaybackSession | null>(null);
  const mounted = useRef(false);
  const terminalReportSent = useRef(false);
  const resumeApplied = useRef(false);
  const [readyToCreate, setReadyToCreate] = useState(false);
  const [streamToken, setStreamToken] = useState("");
  const [message, setMessage] = useState("");
  const cache = useQueryClient();
  const resume = useQuery({ queryKey: ["progress", token, item.Id], queryFn: () => api.progress(token, item.Id) });
  const create = useMutation({
    mutationFn: () => api.startPlayback(token, item.Id, versionId, resume.data?.durationMs ?? 0),
    onSuccess: value => {
      if (!mounted.current) {
        void api.stopPlayback(token, value.id).catch(() => undefined);
        return;
      }
      session.current = value;
      sequence.current = value.sequence;
      setStreamToken(value.streamToken);
    },
    onError: () => { if (mounted.current) setMessage("无法建立播放会话。"); },
  });
  const send = async (state: string): Promise<boolean> => {
    const current = session.current; const element = video.current;
    if (!current || !element) return false;
    const terminal = state === "ended" || state === "stopped";
    if (terminalReportSent.current) return terminal;
    if (terminal) terminalReportSent.current = true;
    const next = ++sequence.current;
    const queued = serial.current.then(async (): Promise<boolean> => {
      try {
        await api.reportPlayback(token, current.id, Math.floor(element.currentTime * 1000), next, state, Math.floor((element.duration || 0) * 1000));
        if (mounted.current) await cache.invalidateQueries({ queryKey: ["progress", token, item.Id] });
        return true;
      } catch (error) {
        if (terminal) terminalReportSent.current = false;
        if (!mounted.current) {
          if (terminal) void api.stopPlayback(token, current.id).catch(() => undefined);
          return false;
        }
        if (error instanceof ApiError && error.status === 429) setMessage("检测到旧播放进度，已保留服务器较新的位置。");
        else setMessage("进度同步暂时失败，播放仍可继续。");
        return false;
      }
    });
    serial.current = queued.then(() => undefined, () => undefined);
    return queued;
  };
  const closePlayer = async () => {
    const stopped = await send("stopped");
    const current = session.current;
    if (!stopped && current) await api.stopPlayback(token, current.id).catch(() => undefined);
    onClose();
  };
  useEffect(() => {
    if (!resume.isFetched || (resume.error && !readyToCreate) || session.current || create.isPending || create.isSuccess) return;
    create.mutate();
  }, [item.Id, versionId, resume.isFetched, resume.error, readyToCreate]);
  useEffect(() => {
    mounted.current = true;
    const refresh = window.setInterval(async () => {
      if (!session.current || terminalReportSent.current) return;
      try { const renewed = await api.renewStream(token, versionId); setStreamToken(renewed.streamToken); }
      catch { if (mounted.current) setMessage("播放授权已过期，请重新打开播放。"); }
    }, 5 * 60 * 1000);
    return () => {
      mounted.current = false;
      window.clearInterval(refresh);
      const current = session.current;
      if (current && !terminalReportSent.current) {
        terminalReportSent.current = true;
        void serial.current.finally(() => api.stopPlayback(token, current.id).catch(() => undefined));
      }
      session.current = null;
    };
  }, [token, versionId]);
  return <section className="player card"><header><div><p className="eyebrow">NOW PLAYING</p><h2>{item.Title}</h2></div><button className="ghost" onClick={() => void closePlayer()}>关闭</button></header>
    {resume.isLoading && <p className="muted">正在读取续播位置…</p>}
    {resume.error && <p className="error">无法读取续播记录。<button className="ghost" onClick={() => { setReadyToCreate(false); void resume.refetch(); }}>重试</button><button onClick={() => setReadyToCreate(true)}>从头开始</button></p>}
    {message && <p className="error" role="status">{message}</p>}
    <video ref={video} controls playsInline preload="metadata" src={streamToken ? api.streamUrl(versionId, streamToken) : undefined}
      onLoadedMetadata={() => { if (!resumeApplied.current && resume.data && video.current) { resumeApplied.current = true; video.current.currentTime = resume.data.positionMs / 1000; } }}
      onPlay={() => void send("playing")} onPause={() => void send("paused")} onEnded={() => void send("ended")} onSeeked={() => void send(video.current?.paused ? "paused" : "playing")} />
    <p className="muted">本地 HTTP Range 直放；容器、编码和字幕兼容能力以实际浏览器验证为准。</p>
  </section>;
}

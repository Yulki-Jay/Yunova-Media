// @vitest-environment jsdom
import React from "react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Dashboard } from "../src/Dashboard";

vi.mock("../src/player", () => ({ Player: ({ item, versionId }: { item: { Title: string }; versionId: string }) => <div role="dialog">{item.Title} ({versionId})</div> }));
afterEach(() => { cleanup(); vi.unstubAllGlobals(); });

describe("Dashboard", () => {
  it("loads a real item detail and lets the user choose a server version", async () => {
    const requested: string[] = [];
    const fetchMock = vi.fn(async (input: RequestInfo | URL) => {
      const raw = input instanceof Request ? input.url : String(input);
      const url = new URL(raw.startsWith("http") ? raw : `http://localhost${raw}`, "http://localhost");
      requested.push(`${url.pathname}${url.search}`);
      if (url.pathname.endsWith("/api/v1/media/sources")) return new Response(JSON.stringify([]));
      if (url.pathname.endsWith("/api/v1/media/collections")) return new Response(JSON.stringify([]));
      if (url.pathname.endsWith("/api/v1/media/items/movie-1")) return new Response(JSON.stringify({
        Item: { Id: "movie-1", Title: "Movie detail", MediaType: "video" },
        Versions: [
          { Id: "available-v", ItemId: "movie-1", SourceId: "source", RelativePath: "movie-1080p.mp4", FileKind: "video", SizeBytes: 10_000_000, MtimeNs: 1, Status: "available", ProbeStatus: "available" },
          { Id: "missing-v", ItemId: "movie-1", SourceId: "source", RelativePath: "movie-old.mp4", FileKind: "video", SizeBytes: 9_000_000, MtimeNs: 1, Status: "missing", ProbeStatus: "available" },
          { Id: "subtitle-v", ItemId: null, SourceId: "source", RelativePath: "captions.srt", FileKind: "subtitle", SizeBytes: 1000, MtimeNs: 1, Status: "available", ProbeStatus: "unavailable" },
        ],
      }));
      return new Response(JSON.stringify({ Items: [{ Id: "movie-1", Title: "Movie detail", MediaType: "video", VersionId: "available-v", FileKind: "video", VersionStatus: "available", ProbeStatus: "available" }], StartIndex: 0, TotalRecordCount: 1 }));
    });
    vi.stubGlobal("fetch", fetchMock);
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(<QueryClientProvider client={client}><Dashboard token="token" logout={() => undefined} /></QueryClientProvider>);
    fireEvent.click(await screen.findByText("Movie detail"));
    expect(await screen.findByRole("heading", { name: "Movie detail" })).toBeTruthy();
    expect(screen.getByText("movie-1080p.mp4")).toBeTruthy();
    expect(screen.getByText("movie-old.mp4")).toBeTruthy();
    expect(screen.getByRole("button", { name: /movie-old.mp4.*源文件缺失.*暂不可播放/ }).hasAttribute("disabled")).toBe(true);
    expect(screen.getByText(/外挂字幕.*浏览器字幕选择尚未接入/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /movie-1080p\.mp4.*播放此版本/ }));
    await waitFor(() => expect(screen.getByRole("dialog").textContent).toContain("Movie detail"));
    expect(requested).toContain("/api/v1/media/items/movie-1");
  });
});

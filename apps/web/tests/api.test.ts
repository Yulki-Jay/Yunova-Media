import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, YunovaApi } from "../src/api";

describe("YunovaApi", () => {
  afterEach(() => { vi.unstubAllGlobals(); });

  it("sends bounded paged search queries without concatenating the search value", async () => {
    const fetchMock = vi.fn().mockResolvedValue(new Response(JSON.stringify({ Items: [] }), { status: 200 }));
    vi.stubGlobal("fetch", fetchMock);
    await new YunovaApi("http://localhost").items("secret", "三体 / 第一季", 100, 500);
    expect(fetchMock).toHaveBeenCalledWith(
      "http://localhost/api/v1/media/items?Limit=100&StartIndex=100&SearchTerm=%E4%B8%89%E4%BD%93+%2F+%E7%AC%AC%E4%B8%80%E5%AD%A3",
      expect.objectContaining({ headers: expect.objectContaining({ "X-Emby-Token": "secret" }) }),
    );
  });

  it("sends stable Emby device metadata with login", async () => {
    const storage = new Map<string, string>();
    vi.stubGlobal("localStorage", { getItem: (key: string) => storage.get(key) ?? null, setItem: (key: string, value: string) => { storage.set(key, value); } });
    vi.stubGlobal("crypto", { randomUUID: () => "device-test-uuid" });
    const fetchMock = vi.fn().mockResolvedValue(new Response(JSON.stringify({ AccessToken: "token", User: { Id: "u", Name: "user" } }), { status: 200 }));
    vi.stubGlobal("fetch", fetchMock);
    await new YunovaApi().login("user", "password");
    const request = fetchMock.mock.calls[0]?.[1] as RequestInit;
    expect(request.headers).toMatchObject({ "X-Emby-Authorization": "MediaBrowser Client=Yunova Web, Device=Browser, DeviceId=device-test-uuid, Version=0.1.0" });
    expect(storage.get("yunova.device-id")).toBe("device-test-uuid");
  });

  it("clamps page size and negative offsets to safe bounds", async () => {
    const fetchMock = vi.fn().mockResolvedValue(new Response(JSON.stringify({ Items: [] }), { status: 200 }));
    vi.stubGlobal("fetch", fetchMock);
    await new YunovaApi().items("token", "", -5, 0);
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/v1/media/items?Limit=1&StartIndex=0",
      expect.anything(),
    );
  });

  it("maps unauthorized responses to an actionable error", async () => {
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response("", { status: 401 })));
    await expect(new YunovaApi().sources("expired")).rejects.toEqual(expect.objectContaining({ status: 401, message: "登录已过期" } satisfies Partial<ApiError>));
  });

  it("requests a specific media item's versions with authenticated scope", async () => {
    const payload = { Item: { Id: "item-1", Title: "电影", MediaType: "video" }, Versions: [] };
    const fetchMock = vi.fn().mockResolvedValue(new Response(JSON.stringify(payload), { status: 200 }));
    vi.stubGlobal("fetch", fetchMock);
    await expect(new YunovaApi("http://localhost").item("secret", "item-1")).resolves.toEqual(payload);
    expect(fetchMock).toHaveBeenCalledWith(
      "http://localhost/api/v1/media/items/item-1",
      expect.objectContaining({ headers: expect.objectContaining({ "X-Emby-Token": "secret" }) }),
    );
  });

  it("returns null for an empty progress response", async () => {
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response(null, { status: 204 })));
    await expect(new YunovaApi().progress("token", "item-id")).resolves.toBeNull();
  });
});

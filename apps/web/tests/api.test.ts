import { describe, expect, it, vi } from "vitest";
import { ApiError, YunovaApi } from "../src/api";

describe("YunovaApi", () => {
  it("encodes search terms and sends token headers", async () => {
    const fetchMock = vi.fn().mockResolvedValue(new Response(JSON.stringify({ Items: [] }), { status: 200 }));
    vi.stubGlobal("fetch", fetchMock);
    await new YunovaApi("http://localhost").items("secret", "三体 / 第一季");
    expect(fetchMock).toHaveBeenCalledWith(
      "http://localhost/api/v1/media/items?Limit=50&SearchTerm=%E4%B8%89%E4%BD%93%20%2F%20%E7%AC%AC%E4%B8%80%E5%AD%A3",
      expect.objectContaining({ headers: expect.objectContaining({ "X-Emby-Token": "secret" }) }),
    );
  });
  it("maps unauthorized responses to an actionable error", async () => {
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response("", { status: 401 })));
    await expect(new YunovaApi().sources("expired")).rejects.toEqual(expect.objectContaining({ status: 401, message: "登录已过期" } satisfies Partial<ApiError>));
  });
});

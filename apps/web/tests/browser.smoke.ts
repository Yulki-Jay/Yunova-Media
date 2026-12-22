import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdtemp, rm, stat } from "node:fs/promises";
import { createServer as createTcpServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { test as playwrightTest, expect } from "@playwright/test";
import { chromium, type Browser } from "playwright";

const browserPath = process.env.YUNOVA_CHROMIUM_PATH;
const ffprobePath = process.env.YUNOVA_FFPROBE_PATH;
const ffmpegPath = process.env.YUNOVA_FFMPEG_PATH;
const databaseUrl = process.env.YUNOVA_TEST_DATABASE_URL;
const mediaFixture = process.env.YUNOVA_MEDIA_FIXTURE;
const databaseIsDisposableLocal = (() => {
  if (!databaseUrl) return false;
  try {
    const url = new URL(databaseUrl);
    const databaseName = decodeURIComponent(url.pathname.replace(/^\//, ""));
    return url.protocol.startsWith("postgres")
      && ["localhost", "127.0.0.1", "::1"].includes(url.hostname)
      && /^yunova_browser_test_[a-f0-9-]{8,}$/i.test(databaseName);
  } catch {
    return false;
  }
})();
const repoRoot = resolve(process.cwd(), "../..");
const mediaFixtureIsPresent = Boolean(mediaFixture);
const canGenerateFixture = Boolean(ffmpegPath);
const enabled = Boolean(browserPath && ffprobePath && databaseIsDisposableLocal && (mediaFixtureIsPresent || canGenerateFixture));
const password = `browser-${randomUUID()}-password`;
let testRoot: string | undefined;
let mediaPath: string | undefined;
let server: ChildProcess | undefined;
let web: ChildProcess | undefined;
let browser: Browser | undefined;
let serverOrigin = "";
let webOrigin = "";
let username = "";

async function freePort(): Promise<number> {
  const socket = createTcpServer();
  socket.listen(0, "127.0.0.1");
  await new Promise<void>(resolveListen => socket.once("listening", resolveListen));
  const address = socket.address();
  if (!address || typeof address === "string") throw new Error("Cannot allocate loopback port");
  const port = address.port;
  await new Promise<void>((resolveClose, reject) => socket.close(error => error ? reject(error) : resolveClose()));
  return port;
}

async function waitReady(url: string): Promise<void> {
  for (let attempt = 0; attempt < 120; attempt += 1) {
    if (server?.exitCode !== null && server?.exitCode !== undefined) throw new Error("Yunova server exited before readiness");
    try {
      const response = await fetch(url);
      if (response.ok) return;
    } catch { /* Wait for loopback server startup. */ }
    await delay(100);
  }
  throw new Error("Yunova loopback server did not become ready");
}

// The opt-in test only migrates an explicitly supplied local yunova_browser_test DB,
// creates unique temporary identities, and copies a supplied fixture or generates WebM.
playwrightTest.describe("real browser M1 smoke", () => {
  playwrightTest.skip(({ browserName }) => !enabled || browserName !== "chromium", "requires YUNOVA_CHROMIUM_PATH, YUNOVA_FFPROBE_PATH, a loopback yunova_browser_test_<unique> database URL, and YUNOVA_MEDIA_FIXTURE or YUNOVA_FFMPEG_PATH");

  playwrightTest.beforeAll("setup local server and fixture", async ({}, testInfo) => {
    testInfo.setTimeout(180_000);
    browser = await chromium.launch({ executablePath: browserPath, headless: true, args: ["--no-sandbox", "--autoplay-policy=no-user-gesture-required"] });
    testRoot = await mkdtemp(join(tmpdir(), "yunova-browser-"));
    mediaPath = join(testRoot, "clip.mp4");
    if (ffmpegPath) {
      execFileSync(ffmpegPath, ["-v", "error", "-f", "lavfi", "-i", "testsrc2=size=320x240:rate=24", "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000", "-t", "8", "-shortest", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-movflags", "+faststart", "-y", mediaPath]);
    } else {
      const fixtureStat = await stat(mediaFixture!);
      if (!fixtureStat.isFile() || fixtureStat.size === 0 || fixtureStat.size > 512 * 1024 * 1024) {
        throw new Error("YUNOVA_MEDIA_FIXTURE must be a non-empty regular file under 512 MiB");
      }
      const extension = extname(mediaFixture!) || ".mkv";
      mediaPath = join(testRoot, `clip${extension}`);
      execFileSync("cp", ["--", mediaFixture!, mediaPath]);
    }

    const serverPort = await freePort();
    const webPort = await freePort();
    serverOrigin = `http://127.0.0.1:${serverPort}`;
    webOrigin = `http://127.0.0.1:${webPort}`;

    const binary = join(repoRoot, "target/debug/yunova-server");
    const serverEnv = { ...process.env, DATABASE_URL: databaseUrl, YUNOVA_BIND: `127.0.0.1:${serverPort}`, YUNOVA_FFPROBE: ffprobePath, YUNOVA_DB_MAX_CONNECTIONS: "2" };
    const migration = spawn(binary, ["--migrate"], { cwd: repoRoot, env: serverEnv, stdio: ["ignore", "pipe", "pipe"] });
    let migrationStderr = "";
    migration.stderr?.on("data", chunk => { migrationStderr += String(chunk); });
    const migrationExitPromise = new Promise<number>(resolveExit => migration.on("exit", code => resolveExit(code ?? 1)));
    const migrationExit = await Promise.race([migrationExitPromise, delay(60_000).then(() => -1)]);
    if (migrationExit !== 0) throw new Error(`Migration failed (${migrationExit}): ${migrationStderr.slice(0, 500)}`);

    username = `browser-${randomUUID()}`;
    const admin = spawn(binary, ["--bootstrap-admin", username], { cwd: repoRoot, env: serverEnv, stdio: ["pipe", "pipe", "pipe"] });
    admin.stdin?.end(`${password}\n`);
    const adminExit = await Promise.race([new Promise<number>(resolveExit => admin.on("exit", code => resolveExit(code ?? 1))), delay(60_000).then(() => -1)]);
    if (adminExit !== 0) {
      const stderr = await new Promise<string>(resolveOutput => { let output = ""; admin.stderr?.on("data", chunk => { output += String(chunk); }); admin.once("exit", () => resolveOutput(output.slice(0, 500))); });
      throw new Error(`Cannot create disposable bootstrap admin (exit ${adminExit}): ${stderr}`);
    }
    server = spawn(binary, [], { cwd: repoRoot, env: serverEnv, stdio: ["ignore", "pipe", "pipe"] });
    await waitReady(`${serverOrigin}/api/v1/health/ready`);
    web = spawn(process.execPath, [join(repoRoot, "node_modules/vite/bin/vite.js"), "--host", "127.0.0.1", "--port", String(webPort), "--strictPort"], {
      cwd: join(repoRoot, "apps/web"), stdio: "ignore", env: { ...process.env, YUNOVA_API_TARGET: serverOrigin },
    });
    await waitReady(`${webOrigin}/`);
  });

  playwrightTest.afterAll(async () => {
    if (browser) await browser.close();
    for (const child of [web, server]) {
      if (child && child.exitCode === null) {
        child.kill("SIGTERM");
        await new Promise<void>(resolveExit => child.once("exit", () => resolveExit()));
      }
    }
    if (mediaPath) await rm(mediaPath, { force: true });
    if (testRoot) await rm(testRoot, { recursive: true, force: true });
  });

  playwrightTest("logs in, scans, plays an actual file, seeks and resumes", async ({ page }) => {
    expect(enabled, "browser E2E prerequisites must be present when this test is selected").toBe(true);
    await page.goto(webOrigin);
    await page.getByLabel("用户名").fill(username);
    await page.getByLabel("密码").fill(password);
    const loginResponse = page.waitForResponse(response => response.url().includes("/Users/AuthenticateByName") && response.status() === 200);
    await page.getByRole("button", { name: "登录 Yunova" }).click();
    const login = await loginResponse;
    if (login.ok()) await page.getByRole("heading", { name: "片源控制台" }).waitFor({ state: "visible" });
    else {
      const body = await login.text().catch(() => "");
      throw new Error(`Web login failed with HTTP ${login.status()}: ${body.slice(0, 300)}`);
    }
    await page.getByLabel("服务端本地媒体目录").fill(testRoot!);
    const addResponse = page.waitForResponse(response => response.url().includes("/api/v1/media/sources") && response.request().method() === "POST");
    await page.getByRole("button", { name: "添加" }).click();
    const added = await addResponse;
    if (!added.ok()) throw new Error(`Source registration failed with HTTP ${added.status()}`);
    await page.getByText(testRoot!, { exact: true }).waitFor({ state: "visible" });
    await page.getByRole("button", { name: "扫描" }).click();
    await page.getByText(/最近任务：succeeded/).waitFor({ state: "visible", timeout: 30_000 });
    await page.reload();
    await page.getByRole("heading", { name: "片源控制台" }).waitFor({ state: "visible" });
    const itemButton = page.getByRole("button", { name: new RegExp(mediaPath!.split("/").at(-1)!.replace(/\.[^.]+$/, "")) });
    await itemButton.waitFor({ state: "visible" });
    await itemButton.click();
    await page.getByRole("heading", { name: "clip" }).waitFor({ state: "visible" });
    const play = page.getByRole("button", { name: "播放此版本" });
    for (let attempt = 0; attempt < 50 && !(await play.isEnabled()); attempt += 1) await delay(100);
    expect(await play.isEnabled()).toBe(true);
    await play.click();
    const video = page.locator("video");
    await expect.poll(() => video.evaluate(element => (element as HTMLVideoElement).readyState)).toBeGreaterThanOrEqual(1);
    const playing = video.evaluate(element => new Promise<void>(resolvePlaying => element.addEventListener("playing", () => resolvePlaying(), { once: true })));
    await video.evaluate(element => (element as HTMLVideoElement).play());
    await playing;
    await expect.poll(() => video.evaluate(element => (element as HTMLVideoElement).currentTime)).toBeGreaterThan(0.2);
    await video.evaluate(element => { (element as HTMLVideoElement).currentTime = 4; });
    await expect.poll(() => video.evaluate(element => Math.round((element as HTMLVideoElement).currentTime))).toBeGreaterThanOrEqual(4);
    await video.evaluate(element => (element as HTMLVideoElement).pause());
    await delay(1_000);
    await page.reload();
    await page.getByRole("heading", { name: "片源控制台" }).waitFor({ state: "visible" });
    await page.getByRole("button", { name: new RegExp(mediaPath!.split("/").at(-1)!.replace(/\.[^.]+$/, "")) }).click();
    await page.getByRole("heading", { name: "clip" }).waitFor({ state: "visible" });
    const resumePlay = page.getByRole("button", { name: "播放此版本" });
    await resumePlay.waitFor({ state: "visible" });
    await resumePlay.click();
    const resumedVideo = page.locator("video");
    await expect.poll(() => resumedVideo.evaluate(element => (element as HTMLVideoElement).currentTime)).toBeGreaterThanOrEqual(3);
    expect(serverOrigin).toContain("127.0.0.1");
  });
});

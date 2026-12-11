import { expect, open, test } from "nsh/test";
import os from "os";
import { listBrowsers, openUrlWith, type BrowserError } from "nsh-browsers";

test("listBrowsers succeeds without capabilities while openUrlWith rejects with ERR_ACCESS_DENIED", () => {
  const browsers = listBrowsers();
  expect(Array.isArray(browsers)).toBe(true);

  let caught: BrowserError | undefined;
  try {
    openUrlWith("https://example.com", "chrome-stable");
  } catch (error) {
    caught = error as BrowserError;
  }

  expect(caught).toBeDefined();
  expect(caught!.code).toBe("ERR_ACCESS_DENIED");
  if (caught!.code === "ERR_ACCESS_DENIED") {
    expect(caught!.permission).toBe("openUrl");
    expect(caught!.resource).toBe("https://example.com");
  }
  expect(caught!.message.includes("openUrl")).toBe(true);

  let invalidUrlError: BrowserError | undefined;
  try {
    openUrlWith("javascript:alert(1)", "chrome-stable");
  } catch (error) {
    invalidUrlError = error as BrowserError;
  }
  expect(invalidUrlError).toBeDefined();
  expect(invalidUrlError!.code).toBe("ERR_NSH_BROWSERS_INVALID_URL");
});

test("denied-cap app renders capability enforcement", async () => {
  const browsers = listBrowsers();
  const hostPlatform = os.platform();
  const appPlatform =
    hostPlatform === "macos" || hostPlatform === "windows" || hostPlatform === "linux" ? hostPlatform : "linux";

  const app = await open("./App.tsx", { platform: appPlatform, width: 800, height: 600 });
  await app.waitFor("text:nsh-browsers capability check");
  await app.waitFor(`text:listBrowsers: ${browsers.length}`);
  await app.waitFor("text:openUrlWith: ERR_ACCESS_DENIED");
  await app.waitFor("text:permission: openUrl");
});

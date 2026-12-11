import { expect, open, test } from "nsh/test";
import os from "os";
import { listBrowsers, openUrlWith, type BrowserError } from "nsh-browsers";

function captureError(fn: () => void): BrowserError {
  try {
    fn();
    throw new Error("expected function to throw");
  } catch (error) {
    return error as BrowserError;
  }
}

test("listBrowsers returns plain metadata objects without executable paths", () => {
  const browsers = listBrowsers();
  expect(Array.isArray(browsers)).toBe(true);

  const ids = new Set<string>();
  let defaultCount = 0;

  for (const browser of browsers) {
    expect(typeof browser.id).toBe("string");
    expect(browser.id.length > 0).toBe(true);
    expect(typeof browser.name).toBe("string");
    expect(browser.name.length > 0).toBe(true);
    expect(typeof browser.channel).toBe("string");
    expect(browser.channel.length > 0).toBe(true);
    expect(
      browser.isDefault === null || browser.isDefault === undefined || typeof browser.isDefault === "boolean",
    ).toBe(true);
    expect("path" in (browser as unknown as Record<string, unknown>)).toBe(false);

    const spread = { ...browser };
    const roundTrip = JSON.parse(JSON.stringify(browser));
    expect(roundTrip).toEqual(spread);

    ids.add(browser.id);
    if (browser.isDefault === true) {
      defaultCount += 1;
    }
  }

  expect(ids.size).toBe(browsers.length);
  expect(defaultCount <= 1).toBe(true);
});

test("openUrlWith rejects unknown ids, invalid URLs, and uninstalled browsers with typed codes", () => {
  const unknown = captureError(() => openUrlWith("https://example.com", "nonexistent-browser"));
  expect(unknown.code).toBe("ERR_NSH_BROWSERS_UNKNOWN_ID");
  if (unknown.code === "ERR_NSH_BROWSERS_UNKNOWN_ID") {
    expect(unknown.browserId).toBe("nonexistent-browser");
  }

  const invalid = captureError(() => openUrlWith("javascript:alert(1)", "chrome-stable"));
  expect(invalid.code).toBe("ERR_NSH_BROWSERS_INVALID_URL");

  const installedIds = listBrowsers().map((b) => b.id);
  const candidateFamilies = [
    ["helium-default", "helium-"],
    ["floorp-default", "floorp-"],
    ["librewolf-default", "librewolf-"],
    ["arc-default", "arc-"],
    ["zen-stable", "zen-"],
    ["safari-stable", "safari-"],
  ] as const;

  const missing = candidateFamilies.find(([, prefix]) => !installedIds.some((id) => id.startsWith(prefix)));
  expect(missing).toBeDefined();
  const notInstalled = captureError(() => openUrlWith("https://example.com", missing![0]));
  expect(notInstalled.code).toBe("ERR_NSH_BROWSERS_NOT_INSTALLED");
  if (notInstalled.code === "ERR_NSH_BROWSERS_NOT_INSTALLED") {
    expect(notInstalled.browserId).toBe(missing![0]);
  }
});

test("playground renders discovered browser metadata", async () => {
  const browsers = listBrowsers();
  const hostPlatform = os.platform();
  const appPlatform =
    hostPlatform === "macos" || hostPlatform === "windows" || hostPlatform === "linux" ? hostPlatform : "linux";

  const app = await open("./App.tsx", { platform: appPlatform, width: 900, height: 700 });
  await app.waitFor("text:nsh-browsers playground");
  await app.waitFor(`text:platform: ${appPlatform} · ${browsers.length} browsers discovered`);
});

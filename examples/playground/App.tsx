import { mount, platform, Scroll, signal, Text, View } from "nsh";
import os from "os";
import { listBrowsers, openUrlWith, type BrowserError, type BrowserInfo } from "nsh-browsers";

export function Playground() {
  let browsers: BrowserInfo[] = [];
  let initialStatus = "Ready";
  try {
    browsers = listBrowsers();
  } catch (error) {
    const err = error as BrowserError;
    initialStatus = `${err.code}: ${err.message}`;
  }
  const status = signal(initialStatus);
  const runtimePlatform = platform.os === "web" || os.arch() === "wasm32" ? "web" : os.platform();
  const snapshot = {
    platform: runtimePlatform,
    platformVersion: platform.version,
    count: browsers.length,
    browsers,
  };

  function handleOpen(id: string) {
    try {
      openUrlWith("https://example.com", id);
      status.set(`Opened https://example.com in ${id}`);
    } catch (error) {
      const err = error as BrowserError;
      status.set(`${err.code}: ${err.message}`);
    }
  }

  return (
    <Scroll class="flex-1 bg-background p-4">
      <View class="gap-3">
        <Text class="text-lg font-semibold text-foreground">nsh-browsers playground</Text>
        <Text class="text-xs text-muted-foreground">
          {`platform: ${runtimePlatform} · ${browsers.length} browsers discovered`}
        </Text>
        <Text testID="status-line" class="text-xs text-foreground">
          {status()}
        </Text>
        <Text testID="e2e-snapshot" class="text-xs text-muted-foreground">
          {`E2E_SNAPSHOT:${JSON.stringify(snapshot)}`}
        </Text>
        <View class="gap-2">
          {browsers.map((browser) => (
            <View
              onPress={() => handleOpen(browser.id)}
              class="rounded border border-border bg-card px-3 py-2"
            >
              <Text class="text-sm font-medium text-foreground">
                {`${browser.name} (${browser.channel})`}
              </Text>
              <Text class="text-xs text-muted-foreground">
                {`id: ${browser.id} · isDefault: ${String(browser.isDefault)}`}
              </Text>
            </View>
          ))}
        </View>
      </View>
    </Scroll>
  );
}

mount(() => <Playground />);

import { mount, Text, View } from "nsh";
import { listBrowsers, openUrlWith, type BrowserError, type BrowserInfo } from "nsh-browsers";

interface DeniedCapture {
  allowed: boolean;
  code: string | null;
  permission: string | null;
  resource: string | null;
}

function captureDenied(fn: () => void): DeniedCapture {
  try {
    fn();
    return { allowed: true, code: null, permission: null, resource: null };
  } catch (error) {
    const err = error as BrowserError;
    if (err.code === "ERR_ACCESS_DENIED") {
      return {
        allowed: false,
        code: err.code,
        permission: err.permission,
        resource: err.resource,
      };
    }
    return {
      allowed: false,
      code: err.code,
      permission: null,
      resource: null,
    };
  }
}

export function DeniedCapApp() {
  let browsers: BrowserInfo[] = [];
  try {
    browsers = listBrowsers();
  } catch {
    browsers = [];
  }
  const openCapture = captureDenied(() => openUrlWith("https://example.com", "chrome-stable"));
  const openStatus = openCapture.allowed ? "ALLOWED" : (openCapture.code ?? "ERROR");

  return (
    <View class="flex-1 gap-2 bg-background p-4">
      <Text class="text-lg font-semibold text-foreground">nsh-browsers capability check</Text>
      <Text class="text-sm text-foreground">{`listBrowsers: ${browsers.length}`}</Text>
      <Text class="text-sm text-foreground">{`openUrlWith: ${openStatus}`}</Text>
      <Text class="text-xs text-muted-foreground">{`permission: ${String(openCapture.permission)}`}</Text>
    </View>
  );
}

mount(() => <DeniedCapApp />);

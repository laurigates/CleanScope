import { Page } from "@playwright/test";

/**
 * Helper functions for CleanScope E2E tests.
 */

/**
 * Wait for the app to fully load and be ready for interaction.
 */
export async function waitForAppReady(page: Page, timeout = 5000): Promise<void> {
  // Wait for the canvas to be visible
  await page.locator("#camera-canvas").waitFor({ state: "visible", timeout });

  // Wait for status bar to be visible
  await page.locator(".status-bar").waitFor({ state: "visible", timeout });
}

/**
 * Get the current connection status from the status indicator.
 */
export async function getConnectionStatus(page: Page): Promise<string | null> {
  const statusText = page.locator(".status-text");
  return await statusText.textContent();
}

/**
 * Check if the device is currently connected.
 */
export async function isConnected(page: Page): Promise<boolean> {
  const statusText = await getConnectionStatus(page);
  return statusText ? !statusText.toLowerCase().includes("waiting") : false;
}

/**
 * Get the current resolution display text.
 */
export async function getResolution(page: Page): Promise<string | null> {
  const resolutionBtn = page.locator(".debug-btn.detected");
  const isVisible = await resolutionBtn.isVisible().catch(() => false);
  return isVisible ? await resolutionBtn.textContent() : null;
}

/**
 * Get the current frame count.
 */
export async function getFrameCount(page: Page): Promise<number> {
  const frameCountEl = page.locator(".frame-count");
  const isVisible = await frameCountEl.isVisible().catch(() => false);

  if (!isVisible) {
    return 0;
  }

  const text = await frameCountEl.textContent();
  const match = text?.match(/(\d+)\s+frames/);
  return match ? parseInt(match[1], 10) : 0;
}

/**
 * Get the build info text.
 */
export async function getBuildInfo(page: Page): Promise<string | null> {
  const buildInfoEl = page.locator(".build-info");
  const isVisible = await buildInfoEl.isVisible().catch(() => false);
  return isVisible ? await buildInfoEl.textContent() : null;
}

/**
 * Click a debug button by its text content.
 */
export async function clickDebugButton(page: Page, text: string): Promise<void> {
  const button = page.locator(`button:has-text('${text}')`);
  await button.click();
}

/**
 * Get canvas element and verify it has rendered content.
 */
export async function getCanvasInfo(page: Page): Promise<{ width: number; height: number }> {
  const canvas = page.locator("#camera-canvas");

  // Get canvas dimensions via JavaScript
  const dimensions = await canvas.evaluate((el: HTMLCanvasElement) => ({
    width: el.width,
    height: el.height,
  }));

  return dimensions as { width: number; height: number };
}

/**
 * Wait for frame count to increase (indicating frames are streaming).
 */
export async function waitForFrames(
  page: Page,
  expectedFrames = 1,
  timeout = 5000,
): Promise<number> {
  const frameCountEl = page.locator(".frame-count");

  const startTime = Date.now();
  while (Date.now() - startTime < timeout) {
    const count = await getFrameCount(page);
    if (count >= expectedFrames) {
      return count;
    }
    await page.waitForTimeout(100);
  }

  throw new Error(
    `Timeout waiting for ${expectedFrames} frames. Current count: ${await getFrameCount(page)}`,
  );
}

/**
 * Dismiss error banner if visible.
 */
export async function dismissError(page: Page): Promise<void> {
  const dismissBtn = page.locator(".error-banner button");
  const errorBanner = page.locator(".error-banner");

  const isVisible = await errorBanner.isVisible().catch(() => false);
  if (isVisible) {
    await dismissBtn.click();
  }
}

/**
 * Get error message text if banner is visible.
 */
export async function getErrorMessage(page: Page): Promise<string | null> {
  const errorBanner = page.locator(".error-banner");
  const isVisible = await errorBanner.isVisible().catch(() => false);

  if (!isVisible) {
    return null;
  }

  const text = await errorBanner.textContent();
  // Remove the dismiss button text
  return text?.replace("Dismiss", "").trim() || null;
}

/**
 * Check if waiting message is displayed (no device connected).
 */
export async function isWaitingForDevice(page: Page): Promise<boolean> {
  const waitingMsg = page.locator(".waiting-message");
  return await waitingMsg.isVisible().catch(() => false);
}

/**
 * Build info as returned by the `get_build_info` Tauri command.
 */
export interface MockBuildInfo {
  version: string;
  git_hash: string;
  build_time: string;
  debug: boolean;
}

/**
 * Optional behaviour for {@link mockTauriBackend}.
 */
export interface MockBackendOptions {
  /** Answer for `check_usb_status`; defaults to disconnected. */
  connected?: boolean;
  /**
   * Extra command answers. A value of `{ reject: "msg" }` makes the command reject with
   * that message; anything else is returned as-is.
   */
  commands?: Record<string, unknown>;
}

/**
 * Install a minimal Tauri IPC stub before the app loads, so the frontend can be
 * exercised against the vite dev server without the Rust backend.
 *
 * Only the commands the app calls on mount (plus `options.commands`) are answered;
 * any other command rejects. Every invoked command name is recorded in
 * `window.__invokedCommands`, and `window.__emitTauriEvent(name, payload)` delivers
 * an event to the app's listeners.
 */
export async function mockTauriBackend(
  page: Page,
  buildInfo: MockBuildInfo,
  options: MockBackendOptions = {},
): Promise<void> {
  await page.addInitScript(
    ({ info, connected, commands }) => {
      let nextId = 1;
      const callbacks = new Map<number, (event: unknown) => void>();
      const listeners = new Map<string, number[]>();
      const invoked: string[] = [];
      Object.assign(window, {
        __invokedCommands: invoked,
        __emitTauriEvent: (event: string, payload: unknown) => {
          for (const id of listeners.get(event) ?? []) {
            callbacks.get(id)?.({ event, id, payload });
          }
        },
        __TAURI_INTERNALS__: {
          transformCallback: (callback: (event: unknown) => void) => {
            const id = nextId++;
            callbacks.set(id, callback);
            return id;
          },
          invoke: async (cmd: string, args: { event?: string; handler?: number } = {}) => {
            invoked.push(cmd);
            if (cmd in commands) {
              const answer = commands[cmd] as { reject?: string } | undefined;
              if (answer && typeof answer === "object" && "reject" in answer) {
                throw answer.reject;
              }
              return answer;
            }
            switch (cmd) {
              case "plugin:event|listen":
                if (args.event && args.handler !== undefined) {
                  listeners.set(args.event, [...(listeners.get(args.event) ?? []), args.handler]);
                }
                return args.handler ?? nextId++;
              case "plugin:event|unlisten":
                return null;
              case "get_build_info":
                return info;
              case "check_usb_status":
                return connected ? { connected: true, info: "Mock camera" } : { connected: false };
              case "get_video_format":
                return "FMT:Auto";
              default:
                throw new Error(`unmocked Tauri command: ${cmd}`);
            }
          },
        },
        __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} },
      });
    },
    { info: buildInfo, connected: options.connected ?? false, commands: options.commands ?? {} },
  );
}

/**
 * Deliver one 2x2 RGB frame to the app, as the backend's `frame-ready` event would.
 * Needs `get_frame` answered with an RGB buffer, see {@link RGB_2X2_FRAME}.
 */
export async function emitFrame(page: Page): Promise<void> {
  await page.evaluate(() => {
    (window as unknown as { __emitTauriEvent: (e: string, p: unknown) => void }).__emitTauriEvent(
      "frame-ready",
      { width: 2, height: 2, format: "rgb" },
    );
  });
}

/** Commands invoked so far through the stub installed by {@link mockTauriBackend}. */
export async function invokedCommands(page: Page): Promise<string[]> {
  return page.evaluate(() => (window as unknown as { __invokedCommands: string[] }).__invokedCommands);
}

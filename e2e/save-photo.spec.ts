import { expect, type Page, test } from "@playwright/test";
import { emitFrame, invokedCommands, type MockBuildInfo, mockTauriBackend } from "./helpers";

/**
 * E2E tests for the user-facing "Save photo" button.
 *
 * The Tauri backend is stubbed; `save_snapshot` itself is covered by the Rust tests in
 * `src-tauri/src/snapshot.rs`. These check that the button is available to every user,
 * is only enabled while a picture is on screen, and reports the outcome.
 */

const RELEASE_BUILD: MockBuildInfo = {
  version: "0.6.1",
  git_hash: "784222b",
  build_time: "2026-12-03 00:00 UTC",
  debug: false,
};

// get_frame returns raw bytes; Playwright serialises the init-script argument as JSON,
// so a plain number array stands in for the ArrayBuffer (Uint8Array accepts both).
const RGB_2X2 = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255];

const SAVED = {
  file_name: "CleanScope_20261203_201205_042.jpg",
  location: "content://media/external/images/media/7",
  size: 12345,
};

function saveButton(page: Page) {
  return page.getByRole("button", { name: "Save photo", exact: true });
}

test("is shown in release builds, disabled while no camera is connected", async ({ page }) => {
  await mockTauriBackend(page, RELEASE_BUILD);
  await page.goto("/");
  await expect(page.locator(".build-info")).toBeVisible();

  await expect(saveButton(page)).toBeVisible();
  await expect(saveButton(page)).toBeDisabled();
});

test("stays disabled until the first frame arrives", async ({ page }) => {
  await mockTauriBackend(page, RELEASE_BUILD, {
    connected: true,
    commands: { get_frame: RGB_2X2 },
  });
  await page.goto("/");
  await expect(page.locator(".build-info")).toBeVisible();
  await expect(saveButton(page)).toBeDisabled();

  await emitFrame(page);
  await expect(saveButton(page)).toBeEnabled();
});

test("saves the current frame and confirms where it went", async ({ page }) => {
  await mockTauriBackend(page, RELEASE_BUILD, {
    connected: true,
    commands: { get_frame: RGB_2X2, save_snapshot: SAVED },
  });
  await page.goto("/");
  await expect(page.locator(".build-info")).toBeVisible();
  await emitFrame(page);

  await saveButton(page).click();

  expect(await invokedCommands(page)).toContain("save_snapshot");
  const notice = page.getByRole("status");
  await expect(notice).toContainText("Saved to Pictures/CleanScope");
  await expect(notice).toContainText(SAVED.file_name);
  await expect(page.locator(".error-banner")).toHaveCount(0);
});

test("shows the error when saving fails", async ({ page }) => {
  await mockTauriBackend(page, RELEASE_BUILD, {
    connected: true,
    commands: {
      get_frame: RGB_2X2,
      save_snapshot: { reject: "Could not save photo: Gallery refused the new photo" },
    },
  });
  await page.goto("/");
  await expect(page.locator(".build-info")).toBeVisible();
  await emitFrame(page);

  await saveButton(page).click();

  await expect(page.locator(".error-banner")).toContainText(
    "Failed to save photo: Could not save photo: Gallery refused the new photo",
  );
  await expect(page.getByRole("status")).toHaveCount(0);
});

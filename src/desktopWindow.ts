export async function revealDesktopWindowWhenReady() {
  if (!isTauriRuntime()) {
    return;
  }

  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().show();
  } catch (error) {
    console.warn("Failed to reveal desktop window.", error);
  }
}

export function isTauriRuntime(globalWindow: Window = window) {
  return "__TAURI_INTERNALS__" in globalWindow;
}

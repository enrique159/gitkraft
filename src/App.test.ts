import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createApp, nextTick } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import App from "./App.vue";
import fixtures from "./shared/ipc/fixtures.json";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), isTauri: vi.fn() }));

function mountApp() {
  const app = createApp(App);
  const container = document.body.appendChild(document.createElement("div"));
  app.mount(container);
  return app;
}
let app: ReturnType<typeof mountApp>;
afterEach(() => {
  app.unmount();
  document.body.replaceChildren();
});

function get(selector: string) {
  const element = document.querySelector<HTMLElement>(selector);
  if (!element) throw new Error("Missing element " + selector);
  return element;
}

async function flushPromises() {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

const ipc = vi.mocked(invoke);
beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(isTauri).mockReturnValue(true);
  ipc.mockResolvedValue(fixtures.success);
});

describe("Git diagnostic", () => {
  it("checks once and displays the Git version", async () => {
    app = mountApp();
    expect(get("[role=status]").textContent?.trim()).toContain("Comprobando");
    await flushPromises();
    expect(ipc).toHaveBeenCalledExactlyOnceWith("check_git");
    expect(get("[role=status]").textContent?.trim()).toBe("Git 2.47.1");
  });
  it("recovers from an absent executable on manual retry", async () => {
    ipc.mockRejectedValueOnce(fixtures.missing);
    app = mountApp();
    await flushPromises();
    expect(document.body.textContent).toContain("No se encontró Git");
    get('[aria-label="Volver a comprobar Git"]').click();
    await nextTick();
    await flushPromises();
    expect(document.body.textContent).toContain("Git 2.47.1");
  });
  it("rejects a mismatched IPC contract without displaying the raw response", async () => {
    ipc.mockResolvedValueOnce({ version: 123, output: "private data" });
    app = mountApp();
    await flushPromises();
    expect(document.body.textContent).toContain("No se pudo comprobar");
    expect(document.body.textContent).not.toContain("private data");
  });
  it("reports a timeout", async () => {
    ipc.mockRejectedValueOnce("GIT_TIMEOUT");
    app = mountApp();
    await flushPromises();
    expect(document.body.textContent).toContain("tardó demasiado");
  });
});

describe("Welcome view", () => {
  it("defaults to the OS theme and allows an override", async () => {
    app = mountApp();
    expect(get(".app").dataset.theme).toBe("system");
    get('[aria-label="Oscuro"]').click();
    await nextTick();
    expect(get(".app").dataset.theme).toBe("dark");
    expect(get('[aria-label="Oscuro"]').getAttribute("aria-pressed")).toBe(
      "true",
    );
  });
  it("selects from the keyboard, escapes the label and preserves it on cancel", async () => {
    app = mountApp();
    ipc.mockResolvedValueOnce("<b>demo</b>").mockResolvedValueOnce(null);
    window.dispatchEvent(
      new KeyboardEvent("keydown", { key: "o", ctrlKey: true, metaKey: true }),
    );
    await flushPromises();
    expect(ipc).toHaveBeenLastCalledWith("select_folder");
    expect(get("h1").textContent?.trim()).toBe("<b>demo</b>");
    expect(document.querySelector("h1 b") !== null).toBe(false);
    get(".primary").click();
    await nextTick();
    await flushPromises();
    expect(get("h1").textContent?.trim()).toBe("<b>demo</b>");
    get(".clear").click();
    await nextTick();
    expect(document.activeElement).toBe(get(".primary"));
    expect(get("h1").textContent?.trim()).toContain("Bienvenido");
  });
  it("reports selector failure without leaking native details", async () => {
    app = mountApp();
    ipc.mockRejectedValueOnce("private path");
    get(".primary").click();
    await nextTick();
    await flushPromises();
    expect(get("[role=alert]").textContent).toContain("No se pudo seleccionar");
    expect(document.body.textContent).not.toContain("private path");
  });
  it("never calls IPC in the web preview", async () => {
    vi.mocked(isTauri).mockReturnValue(false);
    app = mountApp();
    get(".primary").click();
    await nextTick();
    await flushPromises();
    expect(document.body.textContent).toContain("Selección simulada");
    expect(document.body.textContent).toContain("proyecto-demo");
    expect(ipc).not.toHaveBeenCalled();
  });
});

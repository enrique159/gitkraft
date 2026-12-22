import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createApp, nextTick } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import App from "./App.vue";
import {
  demoRepository,
  demoStatus,
  demoHistory,
  demoDiff,
} from "./shared/ipc/repository-demo";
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
  it("opens from the keyboard, escapes the name and preserves the session on cancel", async () => {
    ipc.mockImplementation(async (command) => {
      if (command === "open_repository")
        return { ...demoRepository, name: "<b>demo</b>" };
      if (command === "get_status") return demoStatus;
      if (command === "list_commits") return demoHistory;
      return fixtures.success;
    });
    app = mountApp();
    window.dispatchEvent(
      new KeyboardEvent("keydown", { key: "o", ctrlKey: true, metaKey: true }),
    );
    await flushPromises();
    expect(
      ipc.mock.calls.some(([command]) => command === "open_repository"),
    ).toBe(true);
    expect(get("h1").textContent?.trim()).toBe("<b>demo</b>");
    expect(document.querySelector("h1 b")).toBeNull();
    ipc.mockResolvedValueOnce(null);
    get(".repo-actions .control").click();
    await flushPromises();
    expect(get("h1").textContent?.trim()).toBe("<b>demo</b>");
    get('[aria-label="Cerrar repositorio"]').click();
    await flushPromises();
    expect(document.activeElement).toBe(get(".primary"));
    expect(get("h1").textContent?.trim()).toContain("Bienvenido");
  });
  it("reports an invalid repository without leaking native details", async () => {
    app = mountApp();
    ipc.mockRejectedValueOnce("NOT_REPOSITORY");
    get(".primary").click();
    await flushPromises();
    expect(get("[role=alert]").textContent).toContain(
      "no pertenece a un repositorio Git",
    );
    ipc.mockRejectedValueOnce("private path");
    get(".primary").click();
    await flushPromises();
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

describe("Repository inspection", () => {
  it("shows both sides of a partially staged file while counting it once", async () => {
    ipc.mockImplementation(async (command, args) => {
      if (command === "open_repository") return demoRepository;
      if (command === "get_status") return demoStatus;
      if (command === "list_commits") return demoHistory;
      if (command === "get_diff")
        return demoDiff(
          (args as { request: Parameters<typeof demoDiff>[0] }).request,
        );
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    expect(get(".repo-nav .count").textContent?.trim()).toBe("2");
    const staged = get('[aria-label="Preparados"]');
    staged.focus();
    staged.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    );
    await flushPromises();
    expect(get(".diff-comparison").textContent).toContain("HEAD");
    expect(get(".diff-lines").textContent).toContain(
      "return tareas.filter(activas);",
    );
    get(".linked-diff button").click();
    await flushPromises();
    expect(get(".diff-comparison").textContent).toContain(
      "Directorio de trabajo",
    );
    expect(get(".diff-lines").textContent).toContain(".sort(porPrioridad)");
  });

  it("keeps the new repository when a previous read resolves later", async () => {
    let resolveOld: (value: typeof demoStatus) => void = () => {};
    let opened = false;
    ipc.mockImplementation(async (command, args) => {
      if (command === "open_repository") {
        if (opened) return { id: "new", name: "Segundo", root: "/segundo" };
        opened = true;
        return demoRepository;
      }
      if (command === "get_status") {
        if (args && "repoId" in args && args.repoId === "demo")
          return new Promise((resolve) => {
            resolveOld = resolve;
          });
        return { ...demoStatus, branch: "actual", files: [] };
      }
      if (command === "list_commits") throw "GIT_TIMEOUT";
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    get(".repo-actions .control").click();
    await flushPromises();
    resolveOld(demoStatus);
    await flushPromises();
    expect(get("h1").textContent?.trim()).toBe("Segundo");
    expect(get(".repo-context").textContent).toContain("actual");
    expect(get(".collection-body").textContent).toContain(
      "Sin cambios locales",
    );
    get(".repo-nav button:last-child").click();
    await nextTick();
    expect(
      get('[aria-labelledby="history-title"] [role="alert"]').textContent,
    ).toContain("tardó demasiado");
  });
});

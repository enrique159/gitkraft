import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createApp, nextTick } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import App from "./App.vue";
import {
  demoRepository,
  demoStatus,
  demoHistory,
  demoCommit,
  demoDiff,
} from "./shared/ipc/repository-demo";
import fixtures from "./shared/ipc/fixtures.json";

vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {},
  invoke: vi.fn(),
  isTauri: vi.fn(),
}));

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

function get<T extends HTMLElement = HTMLElement>(selector: string): T {
  const element = document.querySelector<HTMLElement>(selector);
  if (!element) throw new Error("Missing element " + selector);
  return element as T;
}

async function flushPromises() {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

const ipc = vi.mocked(invoke);
const defaultSettings = {
  rememberRepositories: true,
  repositories: [],
  identity: { name: null, email: null },
  shortcuts: {
    openRepository: "Mod+O",
    searchHistory: "Mod+F",
    createCommit: "Mod+Enter",
  },
};
Object.defineProperty(HTMLDialogElement.prototype, "showModal", {
  configurable: true,
  value() {
    this.setAttribute("open", "");
  },
});
Object.defineProperty(HTMLDialogElement.prototype, "close", {
  configurable: true,
  value() {
    this.removeAttribute("open");
  },
});
beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(isTauri).mockReturnValue(true);
  ipc.mockImplementation(async (command) => {
    if (command === "get_app_settings") return defaultSettings;
    return fixtures.success;
  });
});

describe("Git diagnostic", () => {
  it("checks once and displays the Git version", async () => {
    app = mountApp();
    expect(get("[role=status]").textContent?.trim()).toContain("Comprobando");
    await flushPromises();
    expect(
      ipc.mock.calls.filter(([command]) => command === "check_git"),
    ).toHaveLength(1);
    expect(
      ipc.mock.calls.filter(([command]) => command === "get_app_settings"),
    ).toHaveLength(1);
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
  it("puts the global identity and recent preference in settings", async () => {
    app = mountApp();
    await flushPromises();
    expect(get('[aria-label="Configuración"]')).toBeTruthy();
    expect(document.querySelector(".remember-option")).toBeNull();
    get('[aria-label="Configuración"]').click();
    await nextTick();
    expect(get(".settings-dialog").hasAttribute("open")).toBe(true);
    expect(get<HTMLInputElement>('[type="checkbox"]').checked).toBe(true);
    get<HTMLInputElement>('[autocomplete="name"]').value = "Ada Lovelace";
    get<HTMLInputElement>('[autocomplete="name"]').dispatchEvent(
      new Event("input", { bubbles: true }),
    );
    get<HTMLInputElement>('[autocomplete="email"]').value =
      "ada@example.invalid";
    get<HTMLInputElement>('[autocomplete="email"]').dispatchEvent(
      new Event("input", { bubbles: true }),
    );
    await nextTick();
    ipc.mockResolvedValueOnce({
      rememberRepositories: true,
      repositories: [],
      identity: { name: "Ada Lovelace", email: "ada@example.invalid" },
      shortcuts: defaultSettings.shortcuts,
    });
    get(".settings-save").click();
    await flushPromises();
    expect(
      ipc.mock.calls.some(([command]) => command === "set_global_identity"),
    ).toBe(true);
    expect(get(".settings-dialog [role=status]").textContent).toContain(
      "Identidad guardada",
    );
  });
  it("opens from the keyboard, escapes the name and preserves the session on cancel", async () => {
    ipc.mockImplementation(async (command) => {
      if (command === "get_app_settings") return defaultSettings;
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
  it("saves a custom shortcut and uses it to open a repository", async () => {
    const updated = {
      ...defaultSettings,
      shortcuts: { ...defaultSettings.shortcuts, openRepository: "Mod+K" },
    };
    ipc.mockImplementation(async (command) => {
      if (command === "get_app_settings") return defaultSettings;
      if (command === "set_shortcut") return updated;
      if (command === "open_repository") return demoRepository;
      if (command === "get_status") return demoStatus;
      if (command === "list_commits") return demoHistory;
      return fixtures.success;
    });
    app = mountApp();
    await flushPromises();
    get('[aria-label="Configuración"]').click();
    await nextTick();
    get<HTMLButtonElement>(
      '[aria-label^="Cambiar atajo para abrir repositorio"]',
    ).click();
    get(".settings-dialog").dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "k",
        ctrlKey: true,
        bubbles: true,
        cancelable: true,
      }),
    );
    await flushPromises();
    expect(
      ipc.mock.calls.some(
        ([command, args]) =>
          command === "set_shortcut" &&
          (args as { action: string; shortcut: string }).shortcut === "Mod+K",
      ),
    ).toBe(true);
    get<HTMLButtonElement>(".settings-close").click();
    await nextTick();
    window.dispatchEvent(
      new KeyboardEvent("keydown", { key: "k", ctrlKey: true }),
    );
    await flushPromises();
    expect(
      ipc.mock.calls.some(([command]) => command === "open_repository"),
    ).toBe(true);
  });
  it("rejects a shortcut that is already assigned", async () => {
    app = mountApp();
    await flushPromises();
    get('[aria-label="Configuración"]').click();
    await nextTick();
    get<HTMLButtonElement>(
      '[aria-label^="Cambiar atajo para buscar en historial"]',
    ).click();
    get(".settings-dialog").dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "o",
        ctrlKey: true,
        metaKey: true,
        bubbles: true,
        cancelable: true,
      }),
    );
    await nextTick();
    expect(get('.settings-dialog [role="alert"]').textContent).toContain(
      "ya está asignada",
    );
    expect(ipc.mock.calls.some(([command]) => command === "set_shortcut")).toBe(
      false,
    );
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

describe("Changes view layout", () => {
  it("collapses navigation and resizes the changes divider with pointer and keyboard", async () => {
    ipc.mockImplementation(async (command) => {
      if (command === "get_app_settings") return defaultSettings;
      if (command === "open_repository") return demoRepository;
      if (command === "get_status") return demoStatus;
      if (command === "list_commits") return demoHistory;
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();

    const navigationToggle = get('[aria-label="Contraer navegación"]');
    expect(navigationToggle.hasAttribute("data-tooltip")).toBe(false);
    expect(navigationToggle.classList.contains("icon-button")).toBe(true);
    expect(get(".navigation").lastElementChild).toBe(navigationToggle);
    navigationToggle.click();
    await nextTick();
    expect(get(".navigation").classList.contains("navigation-collapsed")).toBe(
      true,
    );
    expect(
      get('[aria-controls="changes-view"]').getAttribute("aria-label"),
    ).toBe("Cambios, 2 archivos");
    expect(get(".repo-nav .nav-label").style.display).toBe("none");
    expect(
      get('[aria-label="Expandir navegación"]').getAttribute("aria-expanded"),
    ).toBe("false");
    get('[aria-label="Expandir navegación"]').click();
    await nextTick();
    expect(get(".repo-nav .nav-label").style.display).not.toBe("none");
    get('[aria-label="Contraer navegación"]').click();
    await nextTick();

    get('[aria-controls="history-view"]').click();
    await flushPromises();
    expect(document.querySelector('[role="separator"]')).toBeNull();
    expect(get(".navigation").classList.contains("navigation-collapsed")).toBe(
      true,
    );
    get('[aria-controls="changes-view"]').click();
    await nextTick();

    const workbench = get(".workbench");
    workbench.getBoundingClientRect = () =>
      ({ left: 10, right: 1010, width: 1000 }) as DOMRect;
    const separator = get('[role="separator"]');
    const pointer = (type: string, clientX: number) => {
      const event = new Event(type, { bubbles: true, cancelable: true });
      Object.defineProperties(event, {
        button: { value: 0 },
        pointerId: { value: 1 },
        clientX: { value: clientX },
      });
      return event;
    };
    separator.dispatchEvent(pointer("pointerdown", 474));
    await nextTick();
    expect(separator.getAttribute("aria-valuenow")).toBe("400");
    separator.dispatchEvent(pointer("pointermove", 494));
    await nextTick();
    expect(separator.getAttribute("aria-valuenow")).toBe("420");
    separator.dispatchEvent(pointer("pointerup", 494));

    separator.dispatchEvent(
      new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true }),
    );
    await nextTick();
    expect(separator.getAttribute("aria-valuenow")).toBe("396");
    separator.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Home", bubbles: true }),
    );
    await nextTick();
    expect(separator.getAttribute("aria-valuenow")).toBe("245");
    separator.dispatchEvent(
      new KeyboardEvent("keydown", { key: "End", bubbles: true }),
    );
    await nextTick();
    expect(separator.getAttribute("aria-valuenow")).toBe("656");
  });
});

describe("Quick branch picker and collaboration", () => {
  const rows = [demoHistory.rows[0]!, demoHistory.rows[1]!] as const;
  const refs = rows.map((row, index) => ({
    name: `refs/heads/${index ? "filtros" : "main"}`,
    id: row.id,
    target: row.id,
    upstream: null,
    symbolic: false,
  }));
  const inventory = {
    version: "reviewed",
    branch: refs[0]!.name,
    head: refs[0]!.id,
    refs,
    remotes: [],
    ahead: null,
    behind: null,
    branchTips: refs.map((ref, index) => ({
      name: ref.name,
      id: ref.id,
      author: rows[index]!.author,
      subject: rows[index]!.subject,
      timestamp: null,
    })),
  };

  async function openCollaboration(
    load: () => unknown,
    respond: (command: string) => unknown = () => fixtures.success,
  ) {
    ipc.mockImplementation(async (command) => {
      if (command === "get_app_settings") return defaultSettings;
      if (command === "open_repository") return demoRepository;
      if (command === "get_status") return demoStatus;
      if (command === "list_commits") return demoHistory;
      if (command === "collaboration_state") return load();
      return respond(command);
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    expect(ipc).not.toHaveBeenCalledWith(
      "collaboration_state",
      expect.anything(),
    );
    const trigger = get(".repo-nav button:nth-child(3)");
    trigger.click();
    await nextTick();
    return trigger;
  }

  it("opens collaboration in the workbench and preserves the draft during navigation", async () => {
    const trigger = await openCollaboration(() => inventory);
    await flushPromises();
    expect(trigger.getAttribute("aria-current")).toBe("page");
    expect(document.activeElement).toBe(trigger);
    expect(get(".workbench > #collaboration-view").tagName).toBe("SECTION");
    expect(document.querySelector("dialog[open]")).toBeNull();
    for (const hidden of ["#changes-view", "#history-view", ".inspector"]) {
      expect(get(hidden).style.display).toBe("none");
    }
    const selected = () => get('[role="tab"][aria-selected="true"]');
    expect(selected().textContent).toContain("Ramas");
    const draft = get<HTMLInputElement>("[role=tabpanel] input");
    draft.value = "mi-rama";
    draft.dispatchEvent(new Event("input", { bubbles: true }));
    for (const [key, id] of [
      ["ArrowRight", "tab-tags"],
      ["End", "tab-remotes"],
      ["ArrowRight", "tab-branches"],
      ["ArrowLeft", "tab-remotes"],
      ["Home", "tab-branches"],
    ] as const) {
      selected().dispatchEvent(new KeyboardEvent("keydown", { key }));
      await nextTick();
      expect(selected().id).toBe(id);
      expect(document.activeElement).toBe(selected());
      expect(get("[role=tabpanel]").getAttribute("aria-labelledby")).toBe(id);
      expect(
        document.querySelectorAll('[role=tab][tabindex="0"]'),
      ).toHaveLength(1);
    }
    expect(get<HTMLInputElement>("[role=tabpanel] input").value).toBe(
      "mi-rama",
    );
    expect(
      ipc.mock.calls.filter(([cmd]) => cmd === "collaboration_state"),
    ).toHaveLength(1);
    const history = get('[aria-controls="history-view"]');
    history.click();
    await nextTick();
    expect(history.getAttribute("aria-current")).toBe("page");
    expect(get("#history-view").style.display).not.toBe("none");
    expect(get("#collaboration-view").style.display).toBe("none");
    trigger.click();
    await flushPromises();
    expect(get<HTMLInputElement>("[role=tabpanel] input").value).toBe(
      "mi-rama",
    );
    expect(ipc).not.toHaveBeenCalledWith(
      "update_collaboration",
      expect.anything(),
    );
  });

  it("hides stale actions after a failed reentry and handles an empty retry", async () => {
    const load = vi
      .fn()
      .mockResolvedValueOnce(inventory)
      .mockRejectedValueOnce("GIT_TIMEOUT")
      .mockResolvedValue({
        ...inventory,
        head: null,
        refs: [],
        branchTips: [],
      });
    const trigger = await openCollaboration(load);
    await flushPromises();
    expect(get("[role=tabpanel] select").textContent).toContain("main");
    get('[aria-controls="changes-view"]').click();
    await nextTick();
    trigger.click();
    await nextTick();
    expect(get("#collaboration-view [role=status]").textContent).toContain(
      "Consultando Git",
    );
    await flushPromises();
    expect(get("#collaboration-view [role=alert]").textContent).toContain(
      "tardó demasiado",
    );
    expect(document.querySelector("[role=tabpanel] fieldset")).toBeNull();
    get("[role=tabpanel] button").click();
    await flushPromises();
    expect(
      document.querySelector("#collaboration-view [role=alert]"),
    ).toBeNull();
    expect(
      get<HTMLSelectElement>("[role=tabpanel] select:disabled")
        .selectedOptions[0]?.textContent,
    ).toContain("Sin ramas locales");
    expect(get("[role=tabpanel] .primary").matches(":disabled")).toBe(true);
    get("#tab-tags").click();
    await nextTick();
    expect(get("[role=tabpanel]").textContent).toContain(
      "Sin etiquetas locales",
    );
    expect(get("[role=tabpanel]").textContent).toContain("Sin remotos");
  });

  it("opens a revision comparison in place and ignores a preview after leaving collaboration", async () => {
    const tracking = "refs/remotes/origin/main";
    let finishPreview: (result: unknown) => void = () => {};
    const trigger = await openCollaboration(
      () => ({
        ...inventory,
        refs: [
          { ...refs[0], upstream: tracking },
          refs[1],
          { ...refs[1], name: tracking },
        ],
        remotes: [
          {
            name: "origin",
            fetchUrl: "https://example.invalid/proyecto",
            pushUrl: "https://example.invalid/proyecto",
            lastFetch: null,
          },
        ],
      }),
      (command) => {
        if (command === "preview_exchange") {
          return new Promise((resolve) => {
            finishPreview = resolve;
          });
        }
        if (command === "compare_revisions") {
          return {
            version: "comparison",
            base: refs[1]!.id,
            target: refs[0]!.id,
            files: [],
          };
        }
        return fixtures.success;
      },
    );
    await flushPromises();
    get("#tab-remotes").click();
    await nextTick();
    const action = (label: string) =>
      Array.from(
        document.querySelectorAll<HTMLButtonElement>(
          "#collaboration-panel button",
        ),
      ).find((button) => button.textContent?.trim() === label)!;
    action("Comparar con seguimiento").click();
    await flushPromises();
    expect(get(".revision-dialog[open]").textContent).toContain(
      "Las revisiones tienen el mismo contenido.",
    );
    expect(get("#collaboration-view").style.display).not.toBe("none");
    expect(trigger.getAttribute("aria-current")).toBe("page");
    get(".revision-dialog .collaboration-heading button").click();
    action("Ver commits de ambos lados").click();
    await nextTick();
    expect(ipc).toHaveBeenCalledWith("preview_exchange", expect.anything());
    get('[aria-controls="history-view"]').click();
    await nextTick();
    trigger.click();
    await nextTick();
    finishPreview({
      remoteKnown: true,
      outgoing: [],
      incoming: [],
      truncated: false,
    });
    await flushPromises();
    expect(document.querySelector("dialog[open]")).toBeNull();
    expect(trigger.getAttribute("aria-current")).toBe("page");
    expect(action("Ver commits de ambos lados").matches(":disabled")).toBe(
      false,
    );
  });

  it("loads on demand, filters local tips and refreshes after a rejected and then successful switch", async () => {
    let attempts = 0;
    ipc.mockImplementation(async (command) => {
      if (command === "get_app_settings") return defaultSettings;
      if (command === "open_repository") return demoRepository;
      if (command === "get_status")
        return {
          ...demoStatus,
          files: [],
          branch: attempts === 2 ? "filtros" : "main",
        };
      if (command === "list_commits") return demoHistory;
      if (command === "collaboration_state") return inventory;
      if (command === "update_collaboration") {
        if (++attempts === 1) throw "BRANCH_BLOCKED";
        return { ...inventory, branch: refs[1]!.name, head: refs[1]!.id };
      }
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    expect(ipc).not.toHaveBeenCalledWith(
      "collaboration_state",
      expect.anything(),
    );
    const trigger = get(".branch-trigger");
    trigger.click();
    await flushPromises();
    const input = get<HTMLInputElement>(".branch-dropdown input");
    expect(document.activeElement).toBe(input);
    expect(get(".branch-option[data-current=true]").textContent).toContain(
      "main",
    );
    expect(ipc).toHaveBeenCalledWith("collaboration_state", {
      repoId: demoRepository.id,
      includeBranchTips: true,
    });
    input.value = "no existe";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    await nextTick();
    expect(get(".branch-dropdown").textContent).toContain(
      "Sin ramas que coincidan",
    );
    input.value = "FILT";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    await nextTick();
    expect(get(".branch-option").textContent).toContain("Leo");
    expect(get(".branch-option").textContent).toContain(
      "Añade el filtro por prioridad",
    );
    input.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    );
    await flushPromises();
    expect(get(".branch-error").textContent).toContain("Git protegió");
    expect(ipc).toHaveBeenCalledWith(
      "update_collaboration",
      expect.objectContaining({
        expectedVersion: "reviewed",
        action: { kind: "switchBranch", name: "refs/heads/filtros" },
      }),
    );
    input.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    );
    await flushPromises();
    expect(attempts).toBe(2);
    expect(trigger.textContent).toContain("filtros");
    expect(trigger.getAttribute("aria-expanded")).toBe("false");
    expect(document.activeElement).toBe(trigger);
  });

  it("asks for confirmation with local changes and lets Escape return to the branch button", async () => {
    ipc.mockImplementation(async (command) => {
      if (command === "get_app_settings") return defaultSettings;
      if (command === "open_repository") return demoRepository;
      if (command === "get_status") return demoStatus;
      if (command === "list_commits") return demoHistory;
      if (command === "collaboration_state") return inventory;
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    const trigger = get(".branch-trigger");
    trigger.click();
    await flushPromises();
    const input = get(".branch-dropdown input");
    input.dispatchEvent(
      new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
    );
    await nextTick();
    input.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    );
    await nextTick();
    expect(get("dialog.branch-review[open]").textContent).toContain(
      "Hay cambios locales",
    );
    expect(ipc).not.toHaveBeenCalledWith(
      "update_collaboration",
      expect.anything(),
    );
    get("dialog.branch-review button").click();
    await nextTick();
    input.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
    );
    await nextTick();
    expect(trigger.getAttribute("aria-expanded")).toBe("false");
    expect(document.activeElement).toBe(trigger);
  });
});

describe("Repository inspection", () => {
  it("searches the complete history and anchors the graph outside the loaded page", async () => {
    const match = demoHistory.rows.find((row) => row.author === "Leo")!;
    ipc.mockImplementation(async (command, args) => {
      if (command === "get_app_settings") return defaultSettings;
      if (command === "open_repository") return demoRepository;
      if (command === "get_status") return demoStatus;
      if (command === "list_commits") {
        if ((args as { anchor?: string }).anchor === match.id)
          return { version: "anchor", cursor: null, rows: [match] };
        return {
          ...demoHistory,
          cursor: "more",
          rows: demoHistory.rows.filter((row) => row.id !== match.id),
        };
      }
      if (command === "get_commit")
        return demoCommit((args as { id: string }).id, null);
      if (command === "search_history") {
        const { term, cursor } = args as {
          term: string;
          cursor: string | null;
        };
        if (term === "leo" && !cursor)
          return { version: "search", cursor: "scan-more", rows: [] };
        if (term === "leo")
          return { version: "search", cursor: null, rows: [match] };
        return { version: "empty", cursor: null, rows: [] };
      }
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    get(".repo-nav button:nth-child(2)").click();
    await nextTick();
    const search = get<HTMLInputElement>("#history-search");
    window.dispatchEvent(
      new KeyboardEvent("keydown", { key: "f", ctrlKey: true, metaKey: true }),
    );
    await nextTick();
    expect(document.activeElement).toBe(search);
    search.value = "LEO";
    search.dispatchEvent(new Event("input", { bubbles: true }));
    await vi.waitFor(() =>
      expect(get(".results mark").textContent).toBe("Leo"),
    );
    expect(
      document.querySelector('[aria-label="Grafo de commits"]'),
    ).toBeNull();
    expect(ipc).toHaveBeenCalledWith(
      "search_history",
      expect.objectContaining({ cursor: "scan-more" }),
    );
    search.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown" }));
    await nextTick();
    expect(document.activeElement).toBe(get(".result-main"));
    get<HTMLButtonElement>(".results .reveal").click();
    await vi.waitFor(() =>
      expect(document.activeElement).toBe(
        get('[aria-label="Grafo de commits"]'),
      ),
    );
    expect(search.value).toBe("");
    expect(get('.commit-row[aria-selected="true"]').textContent).toContain(
      "Añade el filtro",
    );
    expect(get('[aria-labelledby="history-title"]').textContent).toContain(
      "Volver al historial",
    );
    search.value = "sin coincidencias";
    search.dispatchEvent(new Event("input", { bubbles: true }));
    await vi.waitFor(() =>
      expect(get('[aria-labelledby="history-title"]').textContent).toContain(
        "Sin coincidencias",
      ),
    );
  });

  it("lets long change lists fill the panel above the commit composer", async () => {
    const files = Array.from({ length: 10 }, (_, id) => ({
      ...demoStatus.files[0],
      id,
      path: `src/file-${id}.ts`,
      index: "M",
      worktree: null,
      untracked: false,
      conflict: false,
      submodule: false,
    }));
    ipc.mockImplementation(async (command) => {
      if (command === "get_app_settings") return defaultSettings;
      if (command === "open_repository") return demoRepository;
      if (command === "get_status") return { ...demoStatus, files };
      if (command === "list_commits") return demoHistory;
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    expect(get(".file-group").querySelector(".files")).toBeTruthy();
    expect(
      get('[aria-label="Staged"] .file-row').getAttribute("aria-setsize"),
    ).toBe("10");
    expect(get(".commit-panel").parentElement).toBe(
      get('[aria-labelledby="changes-title"]'),
    );
  });

  it("reviews both versions before staging and keeps a commit draft on failure", async () => {
    const stagedStatus = {
      ...demoStatus,
      version: "after-stage",
      indexVersion: "index-after-stage",
      files: demoStatus.files.map((file, index) =>
        index === 0 ? { ...file, index: "M", worktree: null } : file,
      ),
    };
    ipc.mockImplementation(async (command, args) => {
      if (command === "open_repository") return demoRepository;
      if (command === "get_app_settings")
        return {
          rememberRepositories: true,
          repositories: [],
          identity: { name: null, email: null },
          shortcuts: defaultSettings.shortcuts,
        };
      if (command === "get_status") return demoStatus;
      if (command === "list_commits") return demoHistory;
      if (command === "get_diff")
        return demoDiff(
          (args as { request: Parameters<typeof demoDiff>[0] }).request,
        );
      if (command === "stage_files") return stagedStatus;
      if (command === "set_global_identity") {
        const request = args as { name: string; email: string };
        return {
          rememberRepositories: true,
          repositories: [],
          identity: { name: request.name, email: request.email },
          shortcuts: defaultSettings.shortcuts,
        };
      }
      if (command === "create_commit") throw "GIT_FAILED";
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    const pending = get('[aria-label="Unstaged"]');
    pending.focus();
    pending.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    );
    await flushPromises();
    get(".file-action").click();
    await flushPromises();
    expect(get(".replace-dialog").hasAttribute("open")).toBe(true);
    expect(get(".replace-dialog").textContent).toContain("Versión staged");
    expect(ipc.mock.calls.some(([command]) => command === "stage_files")).toBe(
      false,
    );
    Array.from(get(".replace-dialog").querySelectorAll("button"))
      .find((button) => button.textContent?.includes("Stage cambio unstaged"))
      ?.click();
    await flushPromises();
    expect(ipc.mock.calls.some(([command]) => command === "stage_files")).toBe(
      true,
    );

    get('[aria-label="Configuración"]').click();
    await nextTick();
    get<HTMLInputElement>('[autocomplete="name"]').value = "Ada Lovelace";
    get<HTMLInputElement>('[autocomplete="name"]').dispatchEvent(
      new Event("input", { bubbles: true }),
    );
    get<HTMLInputElement>('[autocomplete="email"]').value =
      "ada@example.invalid";
    get<HTMLInputElement>('[autocomplete="email"]').dispatchEvent(
      new Event("input", { bubbles: true }),
    );
    await nextTick();
    get(".settings-save").click();
    await flushPromises();
    get(".settings-close").click();
    get<HTMLTextAreaElement>("#commit-message").value = "Keep this draft";
    get<HTMLTextAreaElement>("#commit-message").dispatchEvent(
      new Event("input", { bubbles: true }),
    );
    await nextTick();
    expect(get(".commit-submit").hasAttribute("disabled")).toBe(false);
    get(".commit-submit").click();
    await flushPromises();
    expect(
      ipc.mock.calls.some(([command]) => command === "create_commit"),
    ).toBe(true);
    expect(get<HTMLTextAreaElement>("#commit-message").value).toBe(
      "Keep this draft",
    );
    expect(get(".commit-form [role=alert]").textContent).toContain(
      "Git no pudo completar la operación",
    );
  });

  it("reviews a worktree diff before discarding it and keeps the staged version", async () => {
    const currentStatus = {
      ...demoStatus,
      files: [demoStatus.files[0]!],
    };
    const restoredStatus = {
      ...currentStatus,
      version: "discarded-worktree-change",
      indexVersion: "same-reviewed-index",
      files: [{ ...currentStatus.files[0]!, worktree: null }],
    };
    ipc.mockImplementation(async (command, args) => {
      if (command === "open_repository") return demoRepository;
      if (command === "get_app_settings") return defaultSettings;
      if (command === "get_status") return currentStatus;
      if (command === "list_commits") return demoHistory;
      if (command === "get_diff")
        return demoDiff(
          (args as { request: Parameters<typeof demoDiff>[0] }).request,
        );
      if (command === "discard_worktree_change") return restoredStatus;
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    get('[aria-label="Unstaged"]').dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    );
    await flushPromises();
    expect(get(".discard-action").textContent).toContain("Descartar");
    get(".discard-action").click();
    await nextTick();
    expect(get(".discard-dialog[open]").textContent).toContain("src/tareas.ts");
    expect(get(".discard-dialog[open]").textContent).toContain(
      "La versión staged se conserva",
    );
    expect(
      ipc.mock.calls.some(([command]) => command === "discard_worktree_change"),
    ).toBe(false);
    get(".discard-confirm").click();
    await flushPromises();
    const call = ipc.mock.calls.find(
      ([command]) => command === "discard_worktree_change",
    );
    expect(call?.[1]).toEqual({
      request: {
        repoId: demoRepository.id,
        expectedVersion: currentStatus.version,
        fileId: currentStatus.files[0]!.id,
        revision: "demo-revision",
      },
    });
    expect(document.querySelector('[aria-label="Unstaged"]')).toBeNull();
    expect(get('[aria-label="Staged"]').textContent).toContain("src/tareas.ts");
  });

  it("shows both sides of a partially staged file while counting it once", async () => {
    ipc.mockImplementation(async (command, args) => {
      if (command === "get_app_settings") return defaultSettings;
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
    const changesPanel = get('[aria-labelledby="changes-title"]');
    const changeScroll = get(".collection-body");
    const commitPanel = get(".commit-panel");
    expect(commitPanel.parentElement).toBe(changesPanel);
    expect(changeScroll.contains(commitPanel)).toBe(false);
    const staged = get('[aria-label="Staged"]');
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
    expect(get(".diff-comparison").textContent).toContain("Working tree");
    expect(get(".diff-lines").textContent).toContain(".sort(porPrioridad)");
  });

  it("offers reviewed hunk actions and sends only the selected hunk", async () => {
    const stagedStatus = {
      ...demoStatus,
      version: "after-hunk",
      files: [
        { ...demoStatus.files[0]!, worktree: null },
        demoStatus.files[1]!,
      ],
    };
    ipc.mockImplementation(async (command, args) => {
      if (command === "get_app_settings") return defaultSettings;
      if (command === "open_repository") return demoRepository;
      if (command === "get_status") return demoStatus;
      if (command === "list_commits") return demoHistory;
      if (command === "get_diff")
        return {
          ...demoDiff(
            (args as { request: Parameters<typeof demoDiff>[0] }).request,
          ),
          hunks: [
            { id: "reviewed-hunk", start: 0, end: 1 },
            { id: "other-hunk", start: 1, end: 2 },
          ],
        };
      if (command === "apply_hunk") return stagedStatus;
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    get('[aria-label="Unstaged"]').dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    );
    await flushPromises();
    const prepare = Array.from(
      document.querySelectorAll<HTMLButtonElement>(".hunk-action-row button"),
    ).find((button) => button.textContent?.trim() === "Preparar");
    expect(prepare).toBeTruthy();
    expect(document.querySelectorAll(".hunk-action-row")).toHaveLength(2);
    prepare!.click();
    await flushPromises();
    expect(ipc).toHaveBeenCalledWith("apply_hunk", {
      repoId: demoRepository.id,
      hunkId: "reviewed-hunk",
      action: "stage",
    });
  });

  it("asks before discarding a reviewed hunk", async () => {
    ipc.mockImplementation(async (command, args) => {
      if (command === "get_app_settings") return defaultSettings;
      if (command === "open_repository") return demoRepository;
      if (command === "get_status") return demoStatus;
      if (command === "list_commits") return demoHistory;
      if (command === "get_diff")
        return {
          ...demoDiff(
            (args as { request: Parameters<typeof demoDiff>[0] }).request,
          ),
          hunks: [{ id: "discard-hunk", start: 0, end: 1 }],
        };
      if (command === "apply_hunk") return demoStatus;
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    get('[aria-label="Unstaged"]').dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    );
    await flushPromises();
    Array.from(
      document.querySelectorAll<HTMLButtonElement>(".hunk-action-row button"),
    )
      .find((button) => button.textContent?.trim() === "Descartar")!
      .click();
    await nextTick();
    expect(
      get('dialog[aria-labelledby="hunk-discard-title"][open]').textContent,
    ).toContain("src/tareas.ts");
    expect(ipc.mock.calls.some(([command]) => command === "apply_hunk")).toBe(
      false,
    );
    get(
      'dialog[aria-labelledby="hunk-discard-title"] .discard-confirm',
    ).click();
    await flushPromises();
    expect(ipc).toHaveBeenCalledWith("apply_hunk", {
      repoId: demoRepository.id,
      hunkId: "discard-hunk",
      action: "discard",
    });
  });

  it("reviews a stash before executing and keeps untracked files excluded by default", async () => {
    const preview = {
      token: "operation-token",
      branch: "main",
      head: demoStatus.head,
      operation: null,
      target: null,
      published: false,
      paths: ["src/tareas.ts"],
      excluded: ["notas.md"],
      sections: [
        { title: "Staged", content: "staged patch", truncated: false },
        { title: "Unstaged", content: "working patch", truncated: false },
      ],
      incoming: [],
      outgoing: [],
      more: false,
    };
    ipc.mockImplementation(async (command) => {
      if (command === "get_app_settings") return defaultSettings;
      if (command === "open_repository") return demoRepository;
      if (command === "get_status") return demoStatus;
      if (command === "list_commits") return demoHistory;
      if (command === "list_stashes")
        return { version: "stash-list", entries: [], truncated: false };
      if (command === "collaboration_state")
        return {
          version: "collab",
          branch: "refs/heads/main",
          head: demoStatus.head,
          refs: [],
          remotes: [],
          ahead: null,
          behind: null,
        };
      if (command === "review_operation") return preview;
      if (command === "execute_operation")
        return { ...demoStatus, version: "after-stash" };
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    get('[aria-controls="recovery-view"]').click();
    await flushPromises();
    get(".recovery-view .primary").click();
    await flushPromises();
    expect(ipc).toHaveBeenCalledWith("review_operation", {
      repoId: demoRepository.id,
      expectedVersion: demoStatus.version,
      action: {
        kind: "saveStash",
        message: "",
        includeUntracked: false,
      },
    });
    expect(get(".operation-dialog[open]").textContent).toContain("notas.md");
    expect(
      ipc.mock.calls.some(([command]) => command === "execute_operation"),
    ).toBe(false);
    get(".operation-actions .primary").click();
    await flushPromises();
    expect(ipc).toHaveBeenCalledWith("execute_operation", {
      repoId: demoRepository.id,
      token: "operation-token",
    });
  });

  it("applies a stash with staged and unstaged restoration selected by default", async () => {
    ipc.mockImplementation(async (command) => {
      if (command === "get_app_settings") return defaultSettings;
      if (command === "open_repository") return demoRepository;
      if (command === "get_status") return demoStatus;
      if (command === "list_commits") return demoHistory;
      if (command === "list_stashes")
        return {
          version: "stash-list-v1",
          entries: [{ id: "stash-id", subject: "stash@{0}: WIP" }],
          truncated: false,
        };
      if (command === "collaboration_state")
        return {
          version: "collab",
          branch: "refs/heads/main",
          head: demoStatus.head,
          refs: [],
          remotes: [],
          ahead: null,
          behind: null,
        };
      if (command === "review_operation")
        return {
          token: "apply-token",
          branch: "main",
          head: demoStatus.head,
          operation: null,
          target: "stash@{0}",
          published: false,
          paths: ["src/tareas.ts"],
          excluded: [],
          sections: [],
          incoming: [],
          outgoing: [],
          more: false,
        };
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    get('[aria-controls="recovery-view"]').click();
    await flushPromises();
    const apply = Array.from(
      document.querySelectorAll<HTMLButtonElement>(".stash-list button"),
    ).find((button) => button.textContent?.trim() === "Aplicar…");
    apply!.click();
    await flushPromises();
    expect(ipc).toHaveBeenCalledWith("review_operation", {
      repoId: demoRepository.id,
      expectedVersion: demoStatus.version,
      action: {
        kind: "applyStash",
        version: "stash-list-v1",
        position: 0,
        restoreIndex: true,
      },
    });
  });

  it("saves a text conflict result before allowing it into the index", async () => {
    const conflictStatus = {
      ...demoStatus,
      version: "conflict-1",
      operation: "merge",
      files: [
        {
          ...demoStatus.files[0]!,
          index: null,
          worktree: null,
          conflict: true,
          untracked: false,
        },
      ],
    };
    const savedStatus = { ...conflictStatus, version: "conflict-2" };
    const resolvedStatus = {
      ...conflictStatus,
      version: "conflict-resolved",
      operation: null,
      files: [],
    };
    let saved = false;
    ipc.mockImplementation(async (command, args) => {
      if (command === "get_app_settings") return defaultSettings;
      if (command === "open_repository") return demoRepository;
      if (command === "get_status") return conflictStatus;
      if (command === "list_commits") return demoHistory;
      if (command === "get_diff")
        return demoDiff(
          (args as { request: Parameters<typeof demoDiff>[0] }).request,
        );
      if (command === "get_conflict")
        return {
          version: saved ? "conflict-2" : "conflict-1",
          fileId: 0,
          path: "src/tareas.ts",
          kind: "text",
          base: {
            mode: "100644",
            objectId: "base",
            content: "base\n",
            binary: false,
          },
          ours: {
            mode: "100644",
            objectId: "ours",
            content: "ours\n",
            binary: false,
          },
          theirs: {
            mode: "100644",
            objectId: "theirs",
            content: "theirs\n",
            binary: false,
          },
          result: saved ? "resolved\n" : "<<<<<<< ours\n",
          resultRevision: saved ? "revision-2" : "revision-1",
        };
      if (command === "save_resolution") {
        saved = true;
        return savedStatus;
      }
      if (command === "mark_resolved") return resolvedStatus;
      return fixtures.success;
    });
    app = mountApp();
    get(".primary").click();
    await flushPromises();
    get('[aria-label="Conflicts"]').dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    );
    await flushPromises();
    expect(get(".conflict-editor").textContent).toContain("Base común");
    const textarea = get<HTMLTextAreaElement>(".conflict-result textarea");
    textarea.value = "resolved\n";
    textarea.dispatchEvent(new Event("input", { bubbles: true }));
    await nextTick();
    get(".conflict-actions .control").click();
    await flushPromises();
    expect(ipc).toHaveBeenCalledWith("save_resolution", {
      request: {
        repoId: demoRepository.id,
        expectedVersion: "conflict-1",
        fileId: 0,
        expectedRevision: "revision-1",
        content: "resolved\n",
      },
    });
    get(".conflict-actions .primary").click();
    await flushPromises();
    expect(ipc).toHaveBeenCalledWith("mark_resolved", {
      request: {
        repoId: demoRepository.id,
        expectedVersion: "conflict-2",
        fileId: 0,
        expectedRevision: "revision-2",
        deleted: false,
      },
    });
  });

  it("keeps the new repository when a previous read resolves later", async () => {
    let resolveOld: (value: typeof demoStatus) => void = () => {};
    let opened = false;
    ipc.mockImplementation(async (command, args) => {
      if (command === "get_app_settings") return defaultSettings;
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
    expect(get(".branch-trigger").textContent).toContain("actual");
    expect(get(".collection-body").textContent).toContain(
      "Sin cambios locales",
    );
    get('[aria-controls="history-view"]').click();
    await nextTick();
    expect(
      get('[aria-labelledby="history-title"] [role="alert"]').textContent,
    ).toContain("tardó demasiado");
  });
});

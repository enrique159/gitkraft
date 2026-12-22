import type { Diff } from "../../shared/ipc/repository";

export interface Line {
  kind: "context" | "added" | "removed" | "note";
  text: string;
  old: number | null;
  next: number | null;
}
export interface Pair {
  left: Line | null;
  right: Line | null;
  note?: Line;
}

export function diffLines(diff: Diff): Line[] {
  const lines = diff.text ? diff.text.replace(/\n$/, "").split("\n") : [];
  let old = 0;
  let next = 0;
  let inHunk = false;
  return lines.map((text, index) => {
    if (diff.kind === "untracked")
      return { kind: "added", text, old: null, next: index + 1 };
    const hunk = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(text);
    if (hunk) {
      old = Number(hunk[1]);
      next = Number(hunk[2]);
      inHunk = true;
    } else if (text.startsWith("diff ")) {
      inHunk = false;
    }
    if (inHunk && text.startsWith("+"))
      return { kind: "added", text: text.slice(1), old: null, next: next++ };
    if (inHunk && text.startsWith("-"))
      return { kind: "removed", text: text.slice(1), old: old++, next: null };
    if (inHunk && text.startsWith(" "))
      return { kind: "context", text: text.slice(1), old: old++, next: next++ };
    if (text.startsWith("\\ No newline")) text = "Sin salto de línea final";
    return { kind: "note", text, old: null, next: null };
  });
}

export function pairLines(lines: readonly Line[]): Pair[] {
  const pairs: Pair[] = [];
  const added: Line[] = [];
  const removed: Line[] = [];
  function flush() {
    for (
      let index = 0;
      index < Math.max(added.length, removed.length);
      index++
    ) {
      pairs.push({ left: removed[index] ?? null, right: added[index] ?? null });
    }
    added.length = 0;
    removed.length = 0;
  }
  for (const line of lines) {
    if (line.kind === "added") added.push(line);
    else if (line.kind === "removed") removed.push(line);
    else {
      flush();
      pairs.push(
        line.kind === "note"
          ? { left: null, right: null, note: line }
          : { left: line, right: line },
      );
    }
  }
  flush();
  return pairs;
}

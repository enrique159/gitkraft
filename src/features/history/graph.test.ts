import { expect, it } from "vitest";
import { demoHistory } from "../../shared/ipc/repository-demo";
import { extendGraph } from "./graph";

it("keeps the same lanes and connections if a page ends at the merge", () => {
  const { rows } = demoHistory;
  const initial = { rows: [], lanes: [], width: 1, nextColor: 0 };
  const full = extendGraph(initial, rows);
  const partial = extendGraph(initial, rows.slice(0, 1));
  expect(partial.lanes.filter(Boolean).map((lane) => lane?.id)).toEqual(
    rows[0]?.parents,
  );
  expect(
    full.rows[0]?.segments.filter(({ part }) => part === "bottom"),
  ).toHaveLength(2);
  expect(extendGraph(partial, rows.slice(1))).toEqual(full);
});

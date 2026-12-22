import type { CommitRow } from "../../shared/ipc/repository";

interface Segment {
  from: number;
  to: number;
  part: "top" | "bottom";
  color: number;
}
interface Lane {
  id: string;
  color: number;
}
export interface GraphRow {
  lane: number;
  color: number;
  segments: Segment[];
}
export interface Graph {
  rows: GraphRow[];
  lanes: (Lane | null)[];
  width: number;
  nextColor: number;
}

export function extendGraph(
  graph: Graph,
  commits: readonly CommitRow[],
): Graph {
  const lanes = graph.lanes.slice();
  const rows = graph.rows.slice();
  let { width, nextColor } = graph;
  const freeLane = () => {
    const index = lanes.indexOf(null);
    return index < 0 ? lanes.length : index;
  };
  for (const commit of commits) {
    const incoming = lanes.findIndex((lane) => lane?.id === commit.id);
    const lane = incoming < 0 ? freeLane() : incoming;
    const color = lanes[lane]?.color ?? nextColor++;
    const segments: Segment[] = [];
    lanes.forEach((active, index) => {
      if (!active) return;
      segments.push({
        from: index,
        to: index,
        part: "top",
        color: active.color,
      });
      if (index !== lane)
        segments.push({
          from: index,
          to: index,
          part: "bottom",
          color: active.color,
        });
    });
    lanes[lane] = null;
    commit.parents.forEach((id, index) => {
      let destination = lanes.findIndex((active) => active?.id === id);
      if (destination < 0) {
        destination = index === 0 ? lane : freeLane();
        lanes[destination] = { id, color: index === 0 ? color : nextColor++ };
      }
      segments.push({
        from: lane,
        to: destination,
        part: "bottom",
        color: lanes[destination]!.color,
      });
    });
    width = Math.max(width, lane + 1, lanes.length);
    rows.push({ lane, color, segments });
  }
  return { rows, lanes, width, nextColor };
}

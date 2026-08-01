import { useEffect, useMemo, useRef, useState } from "react";
import { listenTaskUpdated, listTasks } from "../api/tasks";
import type { TaskSnapshot } from "../types";

const ACTIVE_TASK_STATUSES = new Set<TaskSnapshot["status"]>(["running", "cancelling"]);
const UI_BLOCKING_TASK_KINDS = new Set<TaskSnapshot["kind"]>(["auth_registry", "inspect", "reverse", "convert", "split", "preview"]);
const TASK_UPDATE_THROTTLE_MS = 150;

export function useBackendTasks() {
  const [tasks, setTasks] = useState<TaskSnapshot[]>([]);
  const tasksRef = useRef<TaskSnapshot[]>([]);

  useEffect(() => {
    let disposed = false;
    let unlisten = () => {};
    let updateTimer: ReturnType<typeof setTimeout> | null = null;
    const pendingUpdates = new Map<string, TaskSnapshot>();

    const updateTasks = (next: TaskSnapshot[]) => {
      tasksRef.current = next;
      if (!disposed) setTasks(next);
    };

    void listTasks()
      .then((items) => updateTasks(mergeTasks(tasksRef.current, items)))
      .catch(() => undefined);

    void listenTaskUpdated((snapshot) => {
      pendingUpdates.set(snapshot.task_id, snapshot);
      if (!ACTIVE_TASK_STATUSES.has(snapshot.status)) {
        flushPendingUpdates();
        return;
      }
      if (!updateTimer) updateTimer = setTimeout(flushPendingUpdates, TASK_UPDATE_THROTTLE_MS);
    }).then((cleanup) => {
      if (disposed) cleanup();
      else unlisten = cleanup;
    });

    return () => {
      disposed = true;
      if (updateTimer) clearTimeout(updateTimer);
      updateTimer = null;
      pendingUpdates.clear();
      unlisten();
    };

    function flushPendingUpdates() {
      if (updateTimer) clearTimeout(updateTimer);
      updateTimer = null;
      if (pendingUpdates.size === 0) return;
      const next = mergeTasks(tasksRef.current, [...pendingUpdates.values()]);
      pendingUpdates.clear();
      updateTasks(next);
    }
  }, []);

  const activeTasks = useMemo(() => tasks.filter((task) => ACTIVE_TASK_STATUSES.has(task.status)), [tasks]);
  const hasBlockingTask = activeTasks.some((task) => UI_BLOCKING_TASK_KINDS.has(task.kind));

  return { tasks, activeTasks, hasBlockingTask };
}

function upsertTask(tasks: TaskSnapshot[], snapshot: TaskSnapshot) {
  const existing = tasks.find((task) => task.task_id === snapshot.task_id);
  if (existing && taskTime(existing.updated_at) > taskTime(snapshot.updated_at)) return tasks;
  const next = tasks.filter((task) => task.task_id !== snapshot.task_id);
  return [snapshot, ...next].slice(0, 100);
}

function mergeTasks(current: TaskSnapshot[], updates: TaskSnapshot[]) {
  return updates.slice().reverse().reduce(upsertTask, current);
}

function taskTime(value: string) {
  const time = Date.parse(value);
  return Number.isNaN(time) ? 0 : time;
}

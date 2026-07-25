import { useEffect, useMemo, useRef, useState } from "react";
import { listenTaskUpdated, listTasks } from "../api/tauri";
import type { TaskSnapshot } from "../types";

const ACTIVE_TASK_STATUSES = new Set<TaskSnapshot["status"]>(["running", "cancelling"]);
const UI_BLOCKING_TASK_KINDS = new Set<TaskSnapshot["kind"]>(["auth_registry", "inspect", "reverse", "convert", "split", "preview"]);

export function useBackendTasks() {
  const [tasks, setTasks] = useState<TaskSnapshot[]>([]);
  const tasksRef = useRef<TaskSnapshot[]>([]);

  useEffect(() => {
    let disposed = false;
    let unlisten = () => {};

    const updateTasks = (next: TaskSnapshot[]) => {
      tasksRef.current = next;
      if (!disposed) setTasks(next);
    };

    void listTasks()
      .then((items) => updateTasks(items))
      .catch(() => undefined);

    void listenTaskUpdated((snapshot) => {
      const next = upsertTask(tasksRef.current, snapshot);
      updateTasks(next);
    }).then((cleanup) => {
      if (disposed) cleanup();
      else unlisten = cleanup;
    });

    return () => {
      disposed = true;
      unlisten();
    };
  }, []);

  const activeTasks = useMemo(() => tasks.filter((task) => ACTIVE_TASK_STATUSES.has(task.status)), [tasks]);
  const hasBlockingTask = activeTasks.some((task) => UI_BLOCKING_TASK_KINDS.has(task.kind));

  return { tasks, activeTasks, hasBlockingTask };
}

function upsertTask(tasks: TaskSnapshot[], snapshot: TaskSnapshot) {
  const next = tasks.filter((task) => task.task_id !== snapshot.task_id);
  return [snapshot, ...next].slice(0, 100);
}

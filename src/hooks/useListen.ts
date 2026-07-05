import { useEffect, useRef } from "react";
import { listen } from "@tauri-apps/api/event";

export function useListen<T>(
  event: string,
  handler: (payload: T) => void
) {
  const handlerRef = useRef(handler);
  handlerRef.current = handler;

  useEffect(() => {
    const unlistenPromise = listen<T>(event, (e) => {
      handlerRef.current(e.payload);
    });
    return () => {
      unlistenPromise.then((fn) => fn());
    };
  }, [event]);
}

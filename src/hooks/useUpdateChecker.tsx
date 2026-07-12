import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

export type UpdateStatus = "idle" | "checking" | "downloading";

export interface UpdateInfo {
  version: string;
  notes: string;
}

interface UpdateCheckerValue {
  status: UpdateStatus;
  latestVersion: string | null;
  updateInfo: UpdateInfo | null;
  progress: number;
  updateError: string | null;
  checkForUpdates: () => Promise<void>;
  startUpdate: () => Promise<boolean>;
  restart: () => Promise<void>;
}

const UpdateCheckerContext = createContext<UpdateCheckerValue | null>(null);

export function UpdateCheckerProvider({ children }: { children: ReactNode }) {
  const [status, setStatus] = useState<UpdateStatus>("idle");
  const [latestVersion, setLatestVersion] = useState<string | null>(null);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [progress, setProgress] = useState(0);
  const [updateError, setUpdateError] = useState<string | null>(null);
  // check() 返回的 update 对象含 downloadAndInstall 方法，用 ref 保存供 startUpdate 调用
  const updateRef = useRef<Awaited<ReturnType<typeof check>> | null>(null);

  const doCheck = async () => {
    setStatus("checking");
    setUpdateError(null);
    try {
      const update = await check();
      updateRef.current = update;
      if (update) {
        setLatestVersion("v" + update.version);
        setUpdateInfo({ version: update.version, notes: update.body ?? "" });
      } else {
        setLatestVersion(null);
        setUpdateInfo(null);
      }
    } catch (e) {
      console.error("检查更新失败:", e);
      setUpdateError("检查更新失败");
    } finally {
      setStatus("idle");
    }
  };

  const startUpdate = async (): Promise<boolean> => {
    const update = updateRef.current;
    if (!update) return false;
    setStatus("downloading");
    setProgress(0);
    setUpdateError(null);
    try {
      let contentLength = 0;
      let downloadedLength = 0;
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") {
          contentLength = event.data.contentLength ?? 0;
        } else if (event.event === "Progress") {
          downloadedLength += event.data.chunkLength;
          if (contentLength > 0) {
            setProgress(Math.min(100, Math.round((downloadedLength / contentLength) * 100)));
          }
        }
      });
      setProgress(100);
      return true;
    } catch (e) {
      console.error("下载更新失败:", e);
      setUpdateError("下载更新失败");
      setStatus("idle");
      return false;
    }
  };

  const restart = async () => {
    await relaunch();
  };

  useEffect(() => {
    doCheck();
    const interval = setInterval(doCheck, 4 * 3600 * 1000);
    return () => clearInterval(interval);
  }, []);

  return (
    <UpdateCheckerContext.Provider
      value={{ status, latestVersion, updateInfo, progress, updateError, checkForUpdates: doCheck, startUpdate, restart }}
    >
      {children}
    </UpdateCheckerContext.Provider>
  );
}

export function useUpdateChecker() {
  const ctx = useContext(UpdateCheckerContext);
  if (!ctx) throw new Error("useUpdateChecker 必须在 UpdateCheckerProvider 内使用");
  return ctx;
}

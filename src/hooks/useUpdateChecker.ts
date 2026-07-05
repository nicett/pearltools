import { useEffect, useState } from "react";
import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { toast } from "sonner";

export type UpdateStatus = "idle" | "checking" | "downloading";

export function useUpdateChecker() {
  const [status, setStatus] = useState<UpdateStatus>("idle");
  const [latestVersion, setLatestVersion] = useState<string | null>(null);

  const doCheck = async () => {
    setStatus("checking");
    try {
      const update = await check();
      if (update) {
        setLatestVersion("v" + update.version);
        const toastId = toast.info(`发现新版本 v${update.version}`, {
          duration: Infinity,
          action: {
            label: "下载并更新",
            onClick: () => {
              setStatus("downloading");
              toast.dismiss(toastId);
              downloadAndInstall(update);
            },
          },
        });
      }
    } catch (e) {
      console.error("检查更新失败:", e);
      toast.error("检查更新失败，请稍后重试");
    } finally {
      setStatus("idle");
    }
  };

  const downloadAndInstall = async (update: Awaited<ReturnType<typeof check>>) => {
    if (!update) return;
    const toastId = toast.info("正在下载更新...", { duration: Infinity });
    try {
      let contentLength = 0;
      let downloadedLength = 0;

      await update.downloadAndInstall((event) => {
        if (event.event === "Started") {
          contentLength = event.data.contentLength ?? 0;
        } else if (event.event === "Progress") {
          downloadedLength += event.data.chunkLength;
          const pct = contentLength > 0
            ? Math.round((downloadedLength / contentLength) * 100)
            : 999;
          toast.info(`正在下载... ${pct}%`, {
            id: toastId,
            duration: Infinity,
          });
        }
      });

      toast.success("下载完成，点击重启应用", {
        id: toastId,
        duration: Infinity,
        action: {
          label: "立即重启",
          onClick: () => relaunch(),
        },
      });
    } catch (e) {
      console.error("下载更新失败:", e);
      toast.error("下载更新失败", { id: toastId });
      setStatus("idle");
    }
  };

  useEffect(() => {
    doCheck();
    const interval = setInterval(doCheck, 4 * 3600 * 1000);
    return () => clearInterval(interval);
  }, []);

  return { status, latestVersion, checkForUpdates: doCheck };
}

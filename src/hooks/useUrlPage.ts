import { useCallback } from "react";
import { useSearchParams } from "react-router-dom";

/**
 * URL 绑定分页 hook。
 *
 * - 状态保存在 URL search params (`?page=2&size=30`)，刷新/分享/回退按钮都能复现。
 * - 当 setter 的值等于默认值时，自动从 URL 删除对应 key，保持 URL 干净。
 * - 改变 size 时把 page 重置到默认（典型用户期望）。
 *
 * @param defaults page 默认 1，size 默认 15。
 */
export function useUrlPage(
  defaults?: { page?: number; size?: number }
): {
  page: number;
  size: number;
  setPage: (n: number) => void;
  setSize: (n: number) => void;
} {
  const [params, setParams] = useSearchParams();

  const defPage = defaults?.page ?? 1;
  const defSize = defaults?.size ?? 15;

  const page = parseInt(params.get("page") ?? String(defPage), 10);
  const size = parseInt(params.get("size") ?? String(defSize), 10);

  const setPage = useCallback(
    (n: number) => {
      setParams((prev) => {
        const next = new URLSearchParams(prev);
        if (n === defPage) {
          next.delete("page");
        } else {
          next.set("page", String(n));
        }
        return next;
      });
    },
    [setParams, defPage]
  );

  const setSize = useCallback(
    (n: number) => {
      setParams((prev) => {
        const next = new URLSearchParams(prev);
        if (n === defSize) {
          next.delete("size");
        } else {
          next.set("size", String(n));
        }
        // 改 size 时把 page 重置到默认（即从 URL 删除）
        next.delete("page");
        return next;
      });
    },
    [setParams, defSize]
  );

  return { page, size, setPage, setSize };
}

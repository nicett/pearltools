import { QueryClient } from "@tanstack/react-query";

/**
 * 全局唯一的 QueryClient 单例。
 *
 * 配置说明：
 * - staleTime: 15_000 (15s)
 *   15s 内查询结果视为"新鲜"，组件重新挂载（如切换页面回来）不会触发新请求，
 *   直接读缓存。超过 15s 后会后台刷新。
 *
 * - gcTime: 5 * 60_000 (5min)
 *   缓存中不再被任何组件订阅的数据，在 5 分钟后才被垃圾回收。
 *   避免短暂离开页面时缓存就丢失。
 *
 * - refetchOnWindowFocus: false
 *   桌面 Tauri 应用切换窗口焦点不该触发刷新（这是浏览器场景的默认行为）。
 *
 * - retry: 1
 *   Tauri command 失败重试一次。后端瞬时错误（如 RPC 连接抖动）有自愈机会，
 *   但不至于卡住 UI 太久。
 */
export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 15_000,
      gcTime: 5 * 60_000,
      refetchOnWindowFocus: false,
      retry: 1,
    },
  },
});

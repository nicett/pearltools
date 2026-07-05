import { invoke } from "@tauri-apps/api/core";

export type LogLevel = "trace" | "debug" | "info" | "warn" | "error";

/**
 * 前端日志工具 — 调用 tauri-plugin-log 写入日志文件。
 *
 * 用法：
 *   import { log } from "@/api/log";
 *   log.info("用户点击了按钮");
 *   log.error("请求失败", { error: err.message });
 */
export const log = {
  trace: (message: string, extra?: Record<string, unknown>) =>
    writeLog("trace", message, extra),
  debug: (message: string, extra?: Record<string, unknown>) =>
    writeLog("debug", message, extra),
  info: (message: string, extra?: Record<string, unknown>) =>
    writeLog("info", message, extra),
  warn: (message: string, extra?: Record<string, unknown>) =>
    writeLog("warn", message, extra),
  error: (message: string, extra?: Record<string, unknown>) =>
    writeLog("error", message, extra),
};

function writeLog(level: LogLevel, message: string, extra?: Record<string, unknown>) {
  const extraStr = extra ? ` | ${JSON.stringify(extra)}` : "";
  invoke("plugin:log|log", { level, message: `[Frontend] ${message}${extraStr}` }).catch(() => {
    // 日志写入失败不影响业务
  });
}

/**
 * Frontend logger that writes to tauri-plugin-log (same log file as Rust)
 * and falls back to console when the plugin is unavailable (e.g. in browser dev).
 * All messages are prefixed with [frontend] so they can be distinguished from
 * backend logs when reading the application log file.
 */

const FRONTEND_LOG_PREFIX = "[frontend]";

function formatMessage(message: string, err?: unknown): string {
  if (err === undefined) return message;
  const errStr = err instanceof Error ? `${err.message}${err.stack ? `\n${err.stack}` : ""}` : String(err);
  return `${message} ${errStr}`;
}

async function logWithPlugin(
  level: "info" | "warn" | "error",
  message: string,
  err?: unknown
): Promise<void> {
  const full = formatMessage(message, err);
  const prefixed = `${FRONTEND_LOG_PREFIX} ${full}`;
  try {
    const log = await import("@tauri-apps/plugin-log");
    switch (level) {
      case "info":
        await log.info(prefixed);
        break;
      case "warn":
        await log.warn(prefixed);
        break;
      case "error":
        await log.error(prefixed);
        break;
    }
  } catch {
    // Plugin not available (e.g. not running in Tauri)
    switch (level) {
      case "info":
        console.info(prefixed);
        break;
      case "warn":
        console.warn(prefixed);
        break;
      case "error":
        console.error(prefixed);
        break;
    }
  }
}

export const logger = {
  info(message: string, err?: unknown): void {
    logWithPlugin("info", message, err);
  },
  warn(message: string, err?: unknown): void {
    logWithPlugin("warn", message, err);
  },
  error(message: string, err?: unknown): void {
    logWithPlugin("error", message, err);
  },
};

/**
 * Registers global handlers so uncaught exceptions and unhandled promise
 * rejections are logged to the application log (same file as Rust) via our
 * logger, making them visible in exported logs for debugging.
 */

import { logger } from "./logger";

function formatUncaughtError(
  message: string,
  source?: string,
  lineno?: number,
  colno?: number,
  error?: Error
): string {
  const parts = [message];
  if (source != null) parts.push(`source: ${source}`);
  if (lineno != null) parts.push(`line: ${lineno}`);
  if (colno != null) parts.push(`col: ${colno}`);
  if (error?.stack) parts.push(`stack: ${error.stack}`);
  else if (error?.message) parts.push(error.message);
  return parts.join(" | ");
}

export function installGlobalErrorHandlers(): void {
  window.onerror = (message, source, lineno, colno, error) => {
    const formatted = formatUncaughtError(
      String(message),
      source ?? undefined,
      lineno ?? undefined,
      colno ?? undefined,
      error ?? undefined
    );
    logger.error("Uncaught exception", formatted);
    return false; // allow default handling (e.g. console) as well
  };

  window.onunhandledrejection = (event: PromiseRejectionEvent) => {
    const reason = event.reason;
    const message =
      reason instanceof Error
        ? `${reason.message}${reason.stack ? `\n${reason.stack}` : ""}`
        : String(reason);
    logger.error("Unhandled promise rejection", message);
    // do not preventDefault(); let the rejection propagate
  };
}

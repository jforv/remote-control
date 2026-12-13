export type TimerSeverity = "normal" | "warning" | "overtime";

export interface TimerEvaluation {
  elapsedLabel: string;
  remainingLabel: string;
  progressRatio: number;
  severity: TimerSeverity;
}

/**
 * Formats a non-negative duration in seconds as `MM:SS` or `HH:MM:SS`.
 */
export function formatDuration(totalSecs: number): string {
  const safe = Math.max(0, Math.floor(totalSecs));
  const hours = Math.floor(safe / 3600);
  const mins = Math.floor((safe % 3600) / 60);
  const secs = safe % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  if (hours > 0) {
    return `${pad(hours)}:${pad(mins)}:${pad(secs)}`;
  }
  return `${pad(mins)}:${pad(secs)}`;
}

/**
 * Evaluates presentation pacing against a target duration (`warning` >= 80%, `overtime` > 100%).
 */
export function evaluateTimerStatus(elapsedSecs: number, targetSecs: number): TimerEvaluation {
  const safeElapsed = Math.max(0, Math.floor(elapsedSecs));
  const safeTarget = Math.max(1, Math.floor(targetSecs));
  const progressRatio = Math.min(1, safeElapsed / safeTarget);

  let severity: TimerSeverity = "normal";
  let remainingLabel: string;
  if (safeElapsed > safeTarget) {
    severity = "overtime";
    remainingLabel = `+${formatDuration(safeElapsed - safeTarget)}`;
  } else {
    if (safeElapsed / safeTarget >= 0.8) {
      severity = "warning";
    }
    remainingLabel = `-${formatDuration(safeTarget - safeElapsed)}`;
  }

  return {
    elapsedLabel: formatDuration(safeElapsed),
    remainingLabel,
    progressRatio,
    severity,
  };
}

import React from "react";

export interface ConnectionBadgeProps {
  state: string;
  label?: string;
}

export const ConnectionBadge: React.FC<ConnectionBadgeProps> = ({ state, label }) => {
  const connected = state === "Connected";
  const color = connected
    ? "var(--accent-connected)"
    : state === "Pairing" || state === "Reconnecting"
      ? "var(--accent-spotlight)"
      : "var(--text-muted)";

  return (
    <span
      role="status"
      style={{
        display: "inline-flex",
        alignItems: "center",
        gap: "8px",
        padding: "6px 12px",
        borderRadius: "var(--radius-full)",
        backgroundColor: "var(--bg-surface)",
        border: "1px solid var(--border-subtle)",
        fontSize: "12px",
        fontWeight: 600,
        color: "var(--text-primary)",
      }}
    >
      <span
        aria-hidden="true"
        style={{
          width: "8px",
          height: "8px",
          borderRadius: "50%",
          backgroundColor: color,
        }}
      />
      {label ?? state}
    </span>
  );
};

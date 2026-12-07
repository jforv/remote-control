import React from "react";

export interface StageButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: "primary" | "secondary" | "danger";
}

export const StageButton: React.FC<StageButtonProps> = ({
  variant = "secondary",
  style,
  children,
  ...rest
}) => {
  const background =
    variant === "primary"
      ? "var(--accent-primary)"
      : variant === "danger"
        ? "var(--accent-laser)"
        : "var(--bg-surface)";

  return (
    <button
      {...rest}
      style={{
        minHeight: "var(--touch-min)",
        minWidth: "var(--touch-min)",
        padding: "0 16px",
        borderRadius: "var(--radius-md)",
        border: "1px solid var(--border-subtle)",
        backgroundColor: background,
        color: "var(--text-primary)",
        fontFamily: "var(--font-sans)",
        fontWeight: 600,
        fontSize: "14px",
        cursor: "pointer",
        display: "inline-flex",
        alignItems: "center",
        justifyContent: "center",
        gap: "8px",
        ...style,
      }}
    >
      {children}
    </button>
  );
};

"use client";

import * as React from "react";
import { motion, Variants } from "framer-motion";
import { cn } from "../utils";

export type HealthStatus = "healthy" | "elevated" | "attention" | "critical";
export type PulseColor = "blue" | "green" | "purple" | "coral" | "amber";

export interface PulseIndicatorProps {
  status?: HealthStatus;
  color?: PulseColor;
  size?: "sm" | "md" | "lg" | "xl";
  showRing?: boolean;
  className?: string;
}

const statusToColor: Record<HealthStatus, PulseColor> = {
  healthy: "green",
  elevated: "blue",
  attention: "amber",
  critical: "coral",
};

const colorClasses: Record<PulseColor, { dot: string; ring: string; glow: string }> = {
  blue: {
    dot: "bg-[var(--pulse-blue,#3b82f6)]",
    ring: "border-[var(--pulse-blue,#3b82f6)]",
    glow: "shadow-[0_0_12px_var(--pulse-blue-glow,rgba(59,130,246,0.4))]",
  },
  green: {
    dot: "bg-[var(--vital-green,#22c55e)]",
    ring: "border-[var(--vital-green,#22c55e)]",
    glow: "shadow-[0_0_12px_var(--vital-green-glow,rgba(34,197,94,0.4))]",
  },
  purple: {
    dot: "bg-[var(--energy-purple,#a855f7)]",
    ring: "border-[var(--energy-purple,#a855f7)]",
    glow: "shadow-[0_0_12px_var(--energy-purple-glow,rgba(168,85,247,0.4))]",
  },
  coral: {
    dot: "bg-[var(--alert-coral,#f87171)]",
    ring: "border-[var(--alert-coral,#f87171)]",
    glow: "shadow-[0_0_12px_var(--alert-coral-glow,rgba(248,113,113,0.4))]",
  },
  amber: {
    dot: "bg-[var(--amber-glow,#fbbf24)]",
    ring: "border-[var(--amber-glow,#fbbf24)]",
    glow: "shadow-[0_0_12px_rgba(251,191,36,0.4)]",
  },
};

const sizeClasses = {
  sm: { dot: "w-2 h-2", ring: "w-4 h-4", container: "w-4 h-4" },
  md: { dot: "w-3 h-3", ring: "w-6 h-6", container: "w-6 h-6" },
  lg: { dot: "w-4 h-4", ring: "w-8 h-8", container: "w-8 h-8" },
  xl: { dot: "w-6 h-6", ring: "w-12 h-12", container: "w-12 h-12" },
};

const pulseVariants: Record<HealthStatus, Variants> = {
  healthy: {
    scale: [1, 1.15, 1],
    opacity: [1, 0.8, 1],
    transition: {
      duration: 1.5,
      repeat: Infinity,
      ease: "easeInOut",
    },
  },
  elevated: {
    scale: [1, 1.2, 1],
    opacity: [1, 0.7, 1],
    transition: {
      duration: 0.8,
      repeat: Infinity,
      ease: "easeInOut",
    },
  },
  attention: {
    scale: [1, 1.25, 1],
    opacity: [1, 0.6, 1],
    transition: {
      duration: 0.6,
      repeat: Infinity,
      ease: "easeInOut",
    },
  },
  critical: {
    scale: [1, 1.3, 1, 1.3, 1],
    opacity: [1, 0.5, 1, 0.5, 1],
    transition: {
      duration: 0.5,
      repeat: Infinity,
      ease: "easeInOut",
    },
  },
};

const ringVariants: Record<HealthStatus, Variants> = {
  healthy: {
    scale: [1, 1.5, 1],
    opacity: [0.4, 0, 0.4],
    transition: {
      duration: 1.5,
      repeat: Infinity,
      ease: "easeOut",
    },
  },
  elevated: {
    scale: [1, 1.8, 1],
    opacity: [0.5, 0, 0.5],
    transition: {
      duration: 0.8,
      repeat: Infinity,
      ease: "easeOut",
    },
  },
  attention: {
    scale: [1, 2, 1],
    opacity: [0.6, 0, 0.6],
    transition: {
      duration: 0.6,
      repeat: Infinity,
      ease: "easeOut",
    },
  },
  critical: {
    scale: [1, 2.2, 1],
    opacity: [0.7, 0, 0.7],
    transition: {
      duration: 0.4,
      repeat: Infinity,
      ease: "easeOut",
    },
  },
};

export function PulseIndicator({
  status = "healthy",
  color,
  size = "md",
  showRing = true,
  className,
}: PulseIndicatorProps) {
  const effectiveColor = color ?? statusToColor[status];
  const colors = colorClasses[effectiveColor];
  const sizes = sizeClasses[size];

  return (
    <div className={cn("relative flex items-center justify-center", sizes.container, className)}>
      {showRing && (
        <motion.div
          className={cn(
            "absolute rounded-full border-2",
            sizes.ring,
            colors.ring
          )}
          variants={ringVariants[status]}
          animate={status}
        />
      )}

      <motion.div
        className={cn(
          "rounded-full",
          sizes.dot,
          colors.dot,
          colors.glow
        )}
        variants={pulseVariants[status]}
        animate={status}
      />
    </div>
  );
}

export interface HeartbeatLineProps {
  status?: HealthStatus;
  color?: PulseColor;
  width?: number;
  height?: number;
  className?: string;
}

export function HeartbeatLine({
  status = "healthy",
  color,
  width = 100,
  height = 24,
  className,
}: HeartbeatLineProps) {
  const effectiveColor = color ?? statusToColor[status];

  const strokeColors: Record<PulseColor, string> = {
    blue: "var(--pulse-blue, #3b82f6)",
    green: "var(--vital-green, #22c55e)",
    purple: "var(--energy-purple, #a855f7)",
    coral: "var(--alert-coral, #f87171)",
    amber: "var(--amber-glow, #fbbf24)",
  };

  const generatePath = (status: HealthStatus): string => {
    const mid = height / 2;
    const peak = height * 0.1;
    const valley = height * 0.9;

    switch (status) {
      case "healthy":
        return `M 0 ${mid} L ${width * 0.3} ${mid} L ${width * 0.35} ${mid - 2} L ${width * 0.4} ${mid} L ${width * 0.45} ${peak} L ${width * 0.5} ${valley} L ${width * 0.55} ${mid} L ${width} ${mid}`;
      case "elevated":
        return `M 0 ${mid} L ${width * 0.2} ${mid} L ${width * 0.25} ${mid - 3} L ${width * 0.3} ${mid} L ${width * 0.35} ${peak} L ${width * 0.42} ${valley} L ${width * 0.48} ${mid} L ${width * 0.6} ${mid} L ${width * 0.65} ${mid - 3} L ${width * 0.7} ${mid} L ${width * 0.75} ${peak} L ${width * 0.82} ${valley} L ${width * 0.88} ${mid} L ${width} ${mid}`;
      case "attention":
        return `M 0 ${mid} L ${width * 0.15} ${mid} L ${width * 0.2} ${mid - 4} L ${width * 0.25} ${mid + 2} L ${width * 0.3} ${peak} L ${width * 0.38} ${valley} L ${width * 0.45} ${mid} L ${width * 0.55} ${mid - 2} L ${width * 0.6} ${mid + 3} L ${width * 0.68} ${peak * 1.2} L ${width * 0.75} ${valley * 0.95} L ${width * 0.82} ${mid} L ${width} ${mid}`;
      case "critical":
        return `M 0 ${mid} L ${width * 0.1} ${mid} L ${width * 0.15} ${peak} L ${width * 0.2} ${valley} L ${width * 0.25} ${mid} L ${width * 0.3} ${peak * 0.8} L ${width * 0.35} ${valley * 1.05} L ${width * 0.4} ${mid} L ${width * 0.5} ${mid} L ${width * 0.55} ${peak} L ${width * 0.6} ${valley} L ${width * 0.65} ${mid} L ${width * 0.7} ${peak * 0.9} L ${width * 0.75} ${valley * 1.02} L ${width * 0.8} ${mid} L ${width} ${mid}`;
      default:
        return `M 0 ${mid} L ${width} ${mid}`;
    }
  };

  const animationDuration = {
    healthy: 2,
    elevated: 1.2,
    attention: 0.8,
    critical: 0.5,
  };

  return (
    <svg
      width={width}
      height={height}
      className={cn("overflow-visible", className)}
      viewBox={`0 0 ${width} ${height}`}
    >
      <motion.path
        d={generatePath(status)}
        fill="none"
        stroke={strokeColors[effectiveColor]}
        strokeWidth={3}
        strokeLinecap="round"
        strokeLinejoin="round"
        opacity={0.3}
        style={{ filter: "blur(4px)" }}
        initial={{ pathLength: 0 }}
        animate={{ pathLength: 1 }}
        transition={{
          duration: animationDuration[status],
          repeat: Infinity,
          ease: "linear",
        }}
      />
      <motion.path
        d={generatePath(status)}
        fill="none"
        stroke={strokeColors[effectiveColor]}
        strokeWidth={2}
        strokeLinecap="round"
        strokeLinejoin="round"
        initial={{ pathLength: 0 }}
        animate={{ pathLength: 1 }}
        transition={{
          duration: animationDuration[status],
          repeat: Infinity,
          ease: "linear",
        }}
      />
    </svg>
  );
}

export interface PulseStatusBadgeProps {
  status: HealthStatus;
  label?: string;
  showPulse?: boolean;
  className?: string;
}

export function PulseStatusBadge({
  status,
  label,
  showPulse = true,
  className,
}: PulseStatusBadgeProps) {
  const effectiveColor = statusToColor[status];

  const bgClasses: Record<PulseColor, string> = {
    blue: "bg-[var(--pulse-blue,#3b82f6)]/10",
    green: "bg-[var(--vital-green,#22c55e)]/10",
    purple: "bg-[var(--energy-purple,#a855f7)]/10",
    coral: "bg-[var(--alert-coral,#f87171)]/10",
    amber: "bg-[var(--amber-glow,#fbbf24)]/10",
  };

  const textClasses: Record<PulseColor, string> = {
    blue: "text-[var(--pulse-blue,#3b82f6)]",
    green: "text-[var(--vital-green,#22c55e)]",
    purple: "text-[var(--energy-purple,#a855f7)]",
    coral: "text-[var(--alert-coral,#f87171)]",
    amber: "text-[var(--amber-glow,#fbbf24)]",
  };

  const defaultLabels: Record<HealthStatus, string> = {
    healthy: "Healthy",
    elevated: "Active",
    attention: "Attention",
    critical: "Critical",
  };

  return (
    <div
      className={cn(
        "inline-flex items-center gap-2 px-3 py-1.5 rounded-full",
        bgClasses[effectiveColor],
        className
      )}
    >
      {showPulse && <PulseIndicator status={status} size="sm" showRing={false} />}
      <span className={cn("text-sm font-medium", textClasses[effectiveColor])}>
        {label ?? defaultLabels[status]}
      </span>
    </div>
  );
}

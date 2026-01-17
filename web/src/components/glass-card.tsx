"use client";

import * as React from "react";
import { cn } from "../utils";

export type GlassVariant = "default" | "elevated" | "subtle" | "blue" | "green" | "purple" | "coral";
export type GlassSize = "sm" | "default" | "lg" | "xl";
export type GlowColor = "none" | "blue" | "green" | "purple" | "coral" | "amber";
export type PulseIntensity = "none" | "gentle" | "healthy" | "elevated" | "critical";
export type HoverEffect = "none" | "lift" | "glow" | "scale";

export interface GlassCardProps extends React.HTMLAttributes<HTMLDivElement> {
  as?: "div" | "article" | "section";
  variant?: GlassVariant;
  size?: GlassSize;
  glow?: GlowColor;
  pulse?: PulseIntensity;
  hover?: HoverEffect;
}

const variantStyles: Record<GlassVariant, string> = {
  default: "bg-white/80 dark:bg-gray-900/80 backdrop-blur-xl border border-gray-200/50 dark:border-gray-700/50",
  elevated: "bg-white/90 dark:bg-gray-900/90 backdrop-blur-2xl border border-gray-200/60 dark:border-gray-700/60 shadow-lg",
  subtle: "bg-white/60 dark:bg-gray-900/60 backdrop-blur-lg border border-gray-200/30 dark:border-gray-700/30",
  blue: "bg-blue-50/80 dark:bg-blue-950/40 backdrop-blur-xl border border-blue-200/50 dark:border-blue-800/50",
  green: "bg-green-50/80 dark:bg-green-950/40 backdrop-blur-xl border border-green-200/50 dark:border-green-800/50",
  purple: "bg-purple-50/80 dark:bg-purple-950/40 backdrop-blur-xl border border-purple-200/50 dark:border-purple-800/50",
  coral: "bg-red-50/80 dark:bg-red-950/40 backdrop-blur-xl border border-red-200/50 dark:border-red-800/50",
};

const sizeStyles: Record<GlassSize, string> = {
  sm: "p-3",
  default: "p-4",
  lg: "p-6",
  xl: "p-8",
};

const glowStyles: Record<GlowColor, string> = {
  none: "",
  blue: "shadow-[0_0_20px_var(--pulse-blue-glow,rgba(59,130,246,0.3))]",
  green: "shadow-[0_0_20px_var(--vital-green-glow,rgba(34,197,94,0.3))]",
  purple: "shadow-[0_0_20px_var(--energy-purple-glow,rgba(168,85,247,0.3))]",
  coral: "shadow-[0_0_20px_var(--alert-coral-glow,rgba(248,113,113,0.3))]",
  amber: "shadow-[0_0_20px_rgba(251,191,36,0.3)]",
};

const hoverStyles: Record<HoverEffect, string> = {
  none: "",
  lift: "hover:translate-y-[-2px] hover:shadow-lg transition-all duration-200",
  glow: "hover:shadow-[0_0_30px_var(--pulse-blue-glow,rgba(59,130,246,0.4))] transition-shadow duration-200",
  scale: "hover:scale-[1.02] transition-transform duration-200",
};

export const GlassCard = React.forwardRef<HTMLDivElement, GlassCardProps>(
  (
    {
      className,
      variant = "default",
      size = "default",
      glow = "none",
      pulse = "none",
      hover = "none",
      as: Component = "div",
      children,
      ...props
    },
    ref
  ) => {
    return (
      <Component
        ref={ref}
        className={cn(
          "rounded-2xl transition-all duration-300",
          variantStyles[variant],
          sizeStyles[size],
          glowStyles[glow],
          hoverStyles[hover],
          className
        )}
        {...props}
      >
        {children}
      </Component>
    );
  }
);
GlassCard.displayName = "GlassCard";

export interface GlassCardHeaderProps extends React.HTMLAttributes<HTMLDivElement> {
  icon?: React.ReactNode;
  action?: React.ReactNode;
}

export const GlassCardHeader = React.forwardRef<HTMLDivElement, GlassCardHeaderProps>(
  ({ className, icon, action, children, ...props }, ref) => {
    return (
      <div
        ref={ref}
        className={cn("flex items-center justify-between mb-4", className)}
        {...props}
      >
        <div className="flex items-center gap-3">
          {icon && <div className="flex-shrink-0">{icon}</div>}
          <div>{children}</div>
        </div>
        {action && <div>{action}</div>}
      </div>
    );
  }
);
GlassCardHeader.displayName = "GlassCardHeader";

export const GlassCardTitle = React.forwardRef<
  HTMLHeadingElement,
  React.HTMLAttributes<HTMLHeadingElement>
>(({ className, ...props }, ref) => (
  <h3
    ref={ref}
    className={cn("text-lg font-semibold text-gray-900 dark:text-gray-100", className)}
    {...props}
  />
));
GlassCardTitle.displayName = "GlassCardTitle";

export const GlassCardDescription = React.forwardRef<
  HTMLParagraphElement,
  React.HTMLAttributes<HTMLParagraphElement>
>(({ className, ...props }, ref) => (
  <p
    ref={ref}
    className={cn("text-sm text-gray-600 dark:text-gray-400", className)}
    {...props}
  />
));
GlassCardDescription.displayName = "GlassCardDescription";

export const GlassCardContent = React.forwardRef<
  HTMLDivElement,
  React.HTMLAttributes<HTMLDivElement>
>(({ className, ...props }, ref) => (
  <div ref={ref} className={cn("", className)} {...props} />
));
GlassCardContent.displayName = "GlassCardContent";

export const GlassCardFooter = React.forwardRef<
  HTMLDivElement,
  React.HTMLAttributes<HTMLDivElement>
>(({ className, ...props }, ref) => (
  <div
    ref={ref}
    className={cn(
      "flex items-center justify-between mt-4 pt-4 border-t border-gray-200/50 dark:border-gray-700/50",
      className
    )}
    {...props}
  />
));
GlassCardFooter.displayName = "GlassCardFooter";

export type MetricColor = "blue" | "green" | "purple" | "coral" | "amber" | "default";

export interface GlassCardMetricProps extends React.HTMLAttributes<HTMLDivElement> {
  value: string | number;
  label: string;
  trend?: {
    value: number;
    isPositive: boolean;
  };
  color?: MetricColor;
}

const metricColorStyles: Record<MetricColor, string> = {
  blue: "text-[var(--pulse-blue,#3b82f6)]",
  green: "text-[var(--vital-green,#22c55e)]",
  purple: "text-[var(--energy-purple,#a855f7)]",
  coral: "text-[var(--alert-coral,#f87171)]",
  amber: "text-[var(--amber-glow,#fbbf24)]",
  default: "text-gray-900 dark:text-gray-100",
};

export const GlassCardMetric = React.forwardRef<HTMLDivElement, GlassCardMetricProps>(
  ({ className, value, label, trend, color = "default", ...props }, ref) => {
    return (
      <div ref={ref} className={cn("", className)} {...props}>
        <div className="flex items-baseline gap-2">
          <span className={cn("text-4xl font-bold", metricColorStyles[color])}>
            {value}
          </span>
          {trend && (
            <span
              className={cn(
                "text-sm font-medium px-2 py-0.5 rounded-full",
                trend.isPositive
                  ? "bg-green-100 dark:bg-green-950/40 text-green-700 dark:text-green-300"
                  : "bg-red-100 dark:bg-red-950/40 text-red-700 dark:text-red-300"
              )}
            >
              {trend.isPositive ? "+" : ""}
              {trend.value}%
            </span>
          )}
        </div>
        <p className="text-sm text-gray-600 dark:text-gray-400 mt-1">{label}</p>
      </div>
    );
  }
);
GlassCardMetric.displayName = "GlassCardMetric";

"use client";

import * as React from "react";
import { useEffect, useRef, useState } from "react";
import { motion } from "framer-motion";
import { cn } from "../utils";

export type WaveformColor = "blue" | "green" | "purple" | "coral" | "amber";

export interface DataPoint {
  value: number; // 0-100 percentage
  label?: string;
}

export interface EkgWaveformProps {
  data?: DataPoint[];
  color?: WaveformColor;
  height?: number;
  animated?: boolean;
  showGrid?: boolean;
  showGlow?: boolean;
  showGradient?: boolean;
  className?: string;
  colors?: WaveformColorConfig;
}

export interface WaveformColorConfig {
  stroke: string;
  fill: string;
  glow: string;
}

const defaultColorConfig: Record<WaveformColor, WaveformColorConfig> = {
  blue: {
    stroke: "var(--pulse-blue, #3b82f6)",
    fill: "var(--pulse-blue, #3b82f6)",
    glow: "var(--pulse-blue-glow, rgba(59, 130, 246, 0.4))",
  },
  green: {
    stroke: "var(--vital-green, #22c55e)",
    fill: "var(--vital-green, #22c55e)",
    glow: "var(--vital-green-glow, rgba(34, 197, 94, 0.4))",
  },
  purple: {
    stroke: "var(--energy-purple, #a855f7)",
    fill: "var(--energy-purple, #a855f7)",
    glow: "var(--energy-purple-glow, rgba(168, 85, 247, 0.4))",
  },
  coral: {
    stroke: "var(--alert-coral, #f87171)",
    fill: "var(--alert-coral, #f87171)",
    glow: "var(--alert-coral-glow, rgba(248, 113, 113, 0.4))",
  },
  amber: {
    stroke: "var(--amber-glow, #fbbf24)",
    fill: "var(--amber-glow, #fbbf24)",
    glow: "rgba(251, 191, 36, 0.4)",
  },
};

function generateSampleData(points: number = 30): DataPoint[] {
  const data: DataPoint[] = [];
  let value = 95;

  for (let i = 0; i < points; i++) {
    const change = (Math.random() - 0.5) * 3;
    value = Math.max(85, Math.min(100, value + change));
    data.push({ value });
  }

  return data;
}

function createSmoothPath(
  data: DataPoint[],
  width: number,
  height: number,
  padding: number = 8
): string {
  if (data.length < 2) return "";

  const chartHeight = height - padding * 2;
  const chartWidth = width - padding * 2;

  const points = data.map((d, i) => ({
    x: padding + (i / (data.length - 1)) * chartWidth,
    y: padding + chartHeight - (d.value / 100) * chartHeight,
  }));

  let path = `M ${points[0].x} ${points[0].y}`;

  for (let i = 1; i < points.length; i++) {
    const prev = points[i - 1];
    const curr = points[i];

    const cp1x = prev.x + (curr.x - prev.x) * 0.5;
    const cp1y = prev.y;
    const cp2x = prev.x + (curr.x - prev.x) * 0.5;
    const cp2y = curr.y;

    path += ` C ${cp1x} ${cp1y}, ${cp2x} ${cp2y}, ${curr.x} ${curr.y}`;
  }

  return path;
}

function createAreaPath(
  data: DataPoint[],
  width: number,
  height: number,
  padding: number = 8
): string {
  const linePath = createSmoothPath(data, width, height, padding);
  if (!linePath) return "";

  const chartWidth = width - padding * 2;

  return `${linePath} L ${padding + chartWidth} ${height - padding} L ${padding} ${height - padding} Z`;
}

export function EkgWaveform({
  data: providedData,
  color = "blue",
  height = 80,
  animated = true,
  showGrid = true,
  showGlow = true,
  showGradient = true,
  className,
  colors: customColors,
}: EkgWaveformProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(300);
  const [data, setData] = useState<DataPoint[]>(providedData || []);

  useEffect(() => {
    const updateWidth = () => {
      if (containerRef.current) {
        setWidth(containerRef.current.offsetWidth);
      }
    };

    updateWidth();
    window.addEventListener("resize", updateWidth);
    return () => window.removeEventListener("resize", updateWidth);
  }, []);

  useEffect(() => {
    if (!providedData) {
      setData(generateSampleData(30));
    } else {
      setData(providedData);
    }
  }, [providedData]);

  const colors = customColors || defaultColorConfig[color];
  const linePath = createSmoothPath(data, width, height);
  const areaPath = createAreaPath(data, width, height);
  const gradientId = `ekg-gradient-${color}-${React.useId()}`;
  const glowId = `ekg-glow-${color}-${React.useId()}`;

  return (
    <div ref={containerRef} className={cn("w-full", className)}>
      <svg
        width={width}
        height={height}
        className="overflow-visible"
        viewBox={`0 0 ${width} ${height}`}
      >
        <defs>
          <linearGradient id={gradientId} x1="0%" y1="0%" x2="0%" y2="100%">
            <stop offset="0%" stopColor={colors.fill} stopOpacity={0.3} />
            <stop offset="100%" stopColor={colors.fill} stopOpacity={0.02} />
          </linearGradient>

          <filter id={glowId} x="-20%" y="-20%" width="140%" height="140%">
            <feGaussianBlur stdDeviation="3" result="coloredBlur" />
            <feMerge>
              <feMergeNode in="coloredBlur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        {showGrid && (
          <g opacity={0.1}>
            {[0.25, 0.5, 0.75].map((ratio) => (
              <line
                key={ratio}
                x1={8}
                y1={height * ratio}
                x2={width - 8}
                y2={height * ratio}
                stroke="currentColor"
                strokeWidth={1}
                strokeDasharray="4 4"
              />
            ))}
          </g>
        )}

        {showGradient && areaPath && (
          <motion.path
            d={areaPath}
            fill={`url(#${gradientId})`}
            initial={animated ? { opacity: 0 } : undefined}
            animate={animated ? { opacity: 1 } : undefined}
            transition={{ duration: 1 }}
          />
        )}

        {showGlow && linePath && (
          <motion.path
            d={linePath}
            fill="none"
            stroke={colors.stroke}
            strokeWidth={4}
            strokeLinecap="round"
            strokeLinejoin="round"
            opacity={0.3}
            filter={`url(#${glowId})`}
            initial={animated ? { pathLength: 0 } : undefined}
            animate={animated ? { pathLength: 1 } : undefined}
            transition={{ duration: 1.5, ease: "easeInOut" }}
          />
        )}

        {linePath && (
          <motion.path
            d={linePath}
            fill="none"
            stroke={colors.stroke}
            strokeWidth={2}
            strokeLinecap="round"
            strokeLinejoin="round"
            initial={animated ? { pathLength: 0 } : undefined}
            animate={animated ? { pathLength: 1 } : undefined}
            transition={{ duration: 1.5, ease: "easeInOut" }}
          />
        )}

        {data.length > 0 && (
          <motion.circle
            cx={width - 8}
            cy={8 + (height - 16) - (data[data.length - 1].value / 100) * (height - 16)}
            r={5}
            fill={colors.stroke}
            initial={animated ? { scale: 0, opacity: 0 } : undefined}
            animate={
              animated
                ? {
                    scale: [1, 1.3, 1],
                    opacity: 1,
                  }
                : undefined
            }
            transition={{
              scale: {
                duration: 1.5,
                repeat: Infinity,
                ease: "easeInOut",
              },
              opacity: { duration: 0.5 },
            }}
            filter={showGlow ? `url(#${glowId})` : undefined}
          />
        )}
      </svg>
    </div>
  );
}

export interface MiniEkgProps {
  value: number;
  trend?: "up" | "down" | "stable";
  color?: WaveformColor;
  width?: number;
  height?: number;
  className?: string;
  colors?: WaveformColorConfig;
}

export function MiniEkg({
  value,
  trend = "stable",
  color = "blue",
  width = 60,
  height = 24,
  className,
  colors: customColors,
}: MiniEkgProps) {
  const colors = customColors || defaultColorConfig[color];

  const generateMiniPath = (): string => {
    const mid = height / 2;
    const variation = trend === "stable" ? 2 : trend === "up" ? 4 : 3;

    return `M 0 ${mid}
            L ${width * 0.3} ${mid}
            L ${width * 0.4} ${mid - variation}
            L ${width * 0.45} ${mid + variation * 0.5}
            L ${width * 0.5} ${mid - variation * 2}
            L ${width * 0.55} ${mid + variation * 1.5}
            L ${width * 0.6} ${mid}
            L ${width} ${mid}`;
  };

  return (
    <svg
      width={width}
      height={height}
      className={cn("overflow-visible", className)}
      viewBox={`0 0 ${width} ${height}`}
    >
      <motion.path
        d={generateMiniPath()}
        fill="none"
        stroke={colors.stroke}
        strokeWidth={1.5}
        strokeLinecap="round"
        strokeLinejoin="round"
        initial={{ pathLength: 0 }}
        animate={{ pathLength: 1 }}
        transition={{
          duration: 1,
          repeat: Infinity,
          ease: "linear",
        }}
      />
    </svg>
  );
}

export interface LiveEkgWaveformProps extends Omit<EkgWaveformProps, "data"> {
  currentValue: number;
  updateInterval?: number;
}

export function LiveEkgWaveform({
  currentValue,
  updateInterval = 2000,
  ...props
}: LiveEkgWaveformProps) {
  const [data, setData] = useState<DataPoint[]>(() => {
    return Array(30).fill(null).map(() => ({ value: currentValue }));
  });

  useEffect(() => {
    const interval = setInterval(() => {
      setData((prev) => {
        const newData = [...prev.slice(1), { value: currentValue }];
        return newData;
      });
    }, updateInterval);

    return () => clearInterval(interval);
  }, [currentValue, updateInterval]);

  return <EkgWaveform data={data} {...props} />;
}

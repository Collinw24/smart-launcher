"use client";

import { useCallback, useEffect, useState } from "react";
import type { SmartLauncherConfig } from "./types";

// Core Launcher
export { SmartLauncher } from "./smart-launcher";
export { HeroSearch } from "./hero-search";
export { usePrefetch } from "./use-prefetch";
export * from "./types";

// Animation & UI Components
export * from "./components";

// Utilities
export { cn } from "./utils";

interface SmartLauncherProviderProps {
  children: React.ReactNode;
  config: Omit<SmartLauncherConfig, "onNavigate"> & {
    onNavigate: (href: string) => void;
  };
}

export function SmartLauncherProvider({ children, config }: SmartLauncherProviderProps) {
  const [open, setOpen] = useState(false);

  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key === "k") {
        e.preventDefault();
        setOpen((o) => !o);
      }

      if (e.key === "Escape" && open) {
        setOpen(false);
      }
    };

    document.addEventListener("keydown", down);
    return () => document.removeEventListener("keydown", down);
  }, [open]);

  // Dynamically import SmartLauncher to avoid SSR issues
  const [SmartLauncherComponent, setSmartLauncherComponent] = useState<React.ComponentType<{
    open: boolean;
    onOpenChange: (open: boolean) => void;
    config: SmartLauncherConfig;
  }> | null>(null);

  useEffect(() => {
    import("./smart-launcher").then((mod) => {
      setSmartLauncherComponent(() => mod.SmartLauncher);
    });
  }, []);

  return (
    <>
      {children}
      {SmartLauncherComponent && (
        <SmartLauncherComponent open={open} onOpenChange={setOpen} config={config} />
      )}
    </>
  );
}

export function useLauncher() {
  const [open, setOpen] = useState(false);

  const openLauncher = useCallback(() => setOpen(true), []);
  const closeLauncher = useCallback(() => setOpen(false), []);
  const toggleLauncher = useCallback(() => setOpen((o) => !o), []);

  useEffect(() => {
    const trigger = () => setOpen(true);
    window.addEventListener("smart-launcher:open", trigger);
    return () => window.removeEventListener("smart-launcher:open", trigger);
  }, []);

  return {
    open,
    setOpen,
    openLauncher,
    closeLauncher,
    toggleLauncher,
  };
}

export function openSmartLauncher() {
  window.dispatchEvent(new CustomEvent("smart-launcher:open"));
}

"use client";

import { useCallback } from "react";
import { motion } from "framer-motion";
import { Search, Sparkles, Command } from "lucide-react";

function cn(...classes: (string | undefined | false)[]) {
  return classes.filter(Boolean).join(" ");
}

interface HeroSearchProps {
  className?: string;
  title?: string;
  subtitle?: string;
  onOpen?: () => void;
}

export function HeroSearch({
  className,
  title = "What are you looking for?",
  subtitle = "Search anything, or type > for commands",
  onOpen,
}: HeroSearchProps) {
  const openLauncher = useCallback(() => {
    if (onOpen) {
      onOpen();
    } else {
      const event = new KeyboardEvent("keydown", {
        key: "k",
        metaKey: true,
        bubbles: true,
      });
      document.dispatchEvent(event);
    }
  }, [onOpen]);

  return (
    <motion.div
      initial={{ opacity: 0, y: 20 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ delay: 0.1, duration: 0.4 }}
      className={cn("w-full", className)}
    >
      <button
        onClick={openLauncher}
        className={cn(
          "group relative w-full overflow-hidden",
          "rounded-2xl border-2 border-transparent",
          "bg-gradient-to-r from-gray-50 to-gray-100 dark:from-gray-800 dark:to-gray-900",
          "hover:border-blue-300 hover:shadow-lg hover:shadow-blue-500/10 dark:hover:border-blue-600",
          "focus:outline-none focus:ring-2 focus:ring-blue-500/50 focus:ring-offset-2",
          "transition-all duration-300 ease-out"
        )}
      >
        {/* Gradient border effect on hover */}
        <div className="absolute inset-0 rounded-2xl bg-gradient-to-r from-blue-500/0 via-blue-500/10 to-blue-500/0 opacity-0 group-hover:opacity-100 transition-opacity duration-500" />

        {/* Animated sparkle accent */}
        <div className="absolute -top-1 -right-1 opacity-0 group-hover:opacity-100 transition-opacity duration-300">
          <motion.div
            animate={{ rotate: [0, 15, -15, 0] }}
            transition={{ duration: 2, repeat: Infinity, ease: "easeInOut" }}
          >
            <Sparkles className="h-5 w-5 text-blue-500" />
          </motion.div>
        </div>

        <div className="relative flex items-center gap-4 px-6 py-5">
          {/* Search icon with pulse effect */}
          <div className="relative">
            <div
              className="absolute inset-0 rounded-full bg-blue-500/20 animate-ping opacity-0 group-hover:opacity-75"
              style={{ animationDuration: "2s" }}
            />
            <div className="relative flex h-12 w-12 items-center justify-center rounded-full bg-blue-100 text-blue-600 group-hover:bg-blue-600 group-hover:text-white transition-colors duration-300 dark:bg-blue-900 dark:text-blue-400">
              <Search className="h-5 w-5" />
            </div>
          </div>

          {/* Search text */}
          <div className="flex-1 text-left">
            <p className="text-lg font-medium text-gray-900 group-hover:text-blue-600 transition-colors dark:text-gray-100">
              {title}
            </p>
            <p className="text-sm text-gray-500 dark:text-gray-400">
              {subtitle.includes(">") ? (
                <>
                  {subtitle.split(">")[0]}
                  <span className="font-mono text-blue-600 dark:text-blue-400">&gt;</span>
                  {subtitle.split(">")[1]}
                </>
              ) : (
                subtitle
              )}
            </p>
          </div>

          {/* Keyboard shortcut */}
          <div className="hidden sm:flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-gray-200/50 border border-gray-300/50 dark:bg-gray-700/50 dark:border-gray-600">
            <Command className="h-3.5 w-3.5 text-gray-500 dark:text-gray-400" />
            <span className="text-sm font-medium text-gray-500 dark:text-gray-400">K</span>
          </div>
        </div>

        {/* Bottom accent line */}
        <div className="absolute bottom-0 left-1/2 -translate-x-1/2 h-0.5 w-0 bg-gradient-to-r from-transparent via-blue-500 to-transparent group-hover:w-3/4 transition-all duration-500" />
      </button>
    </motion.div>
  );
}

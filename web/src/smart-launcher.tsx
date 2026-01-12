"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { Command } from "cmdk";
import { motion, AnimatePresence } from "framer-motion";
import {
  Search,
  Loader2,
  Sparkles,
  ArrowRight,
  ChevronRight,
  X,
  Zap,
  Home,
  User,
  FileText,
  Settings,
  Package,
  DollarSign,
  Calendar,
  Mail,
  Phone,
  Tag,
  Folder,
  Clock,
  AlertTriangle,
  CheckCircle,
  Plus,
  Command as CommandIcon,
} from "lucide-react";
import type {
  SearchResult,
  LauncherCommand,
  SearchResponse,
  SuggestionsResponse,
  ActionContext,
  SmartLauncherConfig,
} from "./types";
import { usePrefetch } from "./use-prefetch";

const DEFAULT_ICONS: Record<string, React.ComponentType<{ className?: string }>> = {
  home: Home,
  user: User,
  "file-text": FileText,
  settings: Settings,
  package: Package,
  dollar: DollarSign,
  calendar: Calendar,
  mail: Mail,
  phone: Phone,
  tag: Tag,
  folder: Folder,
  clock: Clock,
  alert: AlertTriangle,
  check: CheckCircle,
  plus: Plus,
  search: Search,
  zap: Zap,
};

const DEFAULT_ACTIONS: Record<string, { label: string; icon: string; color: string }> = {
  create: { label: "Create", icon: "plus", color: "bg-green-500" },
  edit: { label: "Edit", icon: "edit", color: "bg-blue-500" },
  delete: { label: "Delete", icon: "trash", color: "bg-red-500" },
  archive: { label: "Archive", icon: "archive", color: "bg-slate-500" },
  send: { label: "Send", icon: "mail", color: "bg-purple-500" },
  call: { label: "Call", icon: "phone", color: "bg-green-500" },
};

function cn(...classes: (string | undefined | false)[]) {
  return classes.filter(Boolean).join(" ");
}

interface SmartLauncherProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  config: SmartLauncherConfig;
}

export function SmartLauncher({ open, onOpenChange, config }: SmartLauncherProps) {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<SearchResult[]>([]);
  const [commands, setCommands] = useState<LauncherCommand[]>([]);
  const [suggestions, setSuggestions] = useState<SuggestionsResponse | null>(null);
  const [isLoading, setIsLoading] = useState(false);
  const [actionContext, setActionContext] = useState<ActionContext | null>(null);
  const abortRef = useRef<AbortController | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  const icons = { ...DEFAULT_ICONS, ...config.icons };
  const actions = { ...DEFAULT_ACTIONS, ...config.actions };

  const { notifyAccess, getAllCached } = usePrefetch(
    config.endpoint,
    config.scopeId
  );

  const buildUrl = useCallback(
    (path: string, params: Record<string, string> = {}) => {
      const url = new URL(path, window.location.origin);
      if (config.scopeId && config.scopeParam) {
        url.searchParams.set(config.scopeParam, config.scopeId);
      }
      Object.entries(params).forEach(([k, v]) => url.searchParams.set(k, v));
      return url.toString();
    },
    [config.scopeId, config.scopeParam]
  );

  useEffect(() => {
    if (!query || query.length < 2) {
      setResults([]);
      setCommands([]);
      setActionContext(null);
      return;
    }

    abortRef.current?.abort();
    const controller = new AbortController();
    abortRef.current = controller;

    const timeoutId = setTimeout(async () => {
      setIsLoading(true);
      try {
        const url = buildUrl(`${config.endpoint}/search`, { q: query });
        const res = await fetch(url, { signal: controller.signal });
        if (res.ok) {
          const data: SearchResponse = await res.json();
          setResults(data.results);
          setCommands(data.commands);
          setActionContext(data.action_context ?? null);
        }
      } catch (e) {
        if ((e as Error).name !== "AbortError") {
          console.error("Search error:", e);
        }
      } finally {
        setIsLoading(false);
      }
    }, 150);

    return () => {
      clearTimeout(timeoutId);
      controller.abort();
    };
  }, [query, buildUrl, config.endpoint]);

  const fetchSuggestions = useCallback(async () => {
    try {
      const url = buildUrl(`${config.endpoint}/suggestions`);
      const res = await fetch(url);
      if (res.ok) {
        const data: SuggestionsResponse = await res.json();

        const prefetched = getAllCached();
        if (prefetched.length > 0) {
          const existingIds = new Set([
            ...data.recent.map((r) => r.id),
            ...data.suggested.map((r) => r.id),
          ]);
          const newPrefetched = prefetched.filter((p) => !existingIds.has(p.id));
          data.suggested = [...newPrefetched.slice(0, 3), ...data.suggested].slice(0, 5);
        }

        setSuggestions(data);
      }
    } catch (e) {
      console.error("Suggestions error:", e);
    }
  }, [buildUrl, config.endpoint, getAllCached]);

  useEffect(() => {
    if (open && config.scopeId) {
      fetchSuggestions();
    }
  }, [open, config.scopeId, fetchSuggestions]);

  const executeAction = useCallback(
    (item: SearchResult, action: ActionContext) => {
      const actionKey = action.action.toLowerCase();
      config.onNavigate(`${item.href}?action=${actionKey}`);
      onOpenChange(false);
      setQuery("");
    },
    [config, onOpenChange]
  );

  const handleSelect = useCallback(
    async (item: SearchResult | LauncherCommand) => {
      if ("type" in item && config.scopeId) {
        notifyAccess(item.type, item.id);

        try {
          await fetch(buildUrl(`${config.endpoint}/select`), {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
              query,
              selected_id: item.id,
              selected_type: item.type,
              result_count: results.length,
            }),
          });
        } catch {
          // Ignore learning errors
        }
      }

      config.onSelect?.(item);

      if ("type" in item && actionContext) {
        executeAction(item, actionContext);
      } else {
        config.onNavigate(item.href);
        onOpenChange(false);
        setQuery("");
      }
    },
    [config, query, results.length, actionContext, executeAction, notifyAccess, buildUrl, onOpenChange]
  );

  const handleDeepPathSelect = useCallback(
    (basePath: string, subPath: string) => {
      config.onNavigate(basePath + subPath);
      onOpenChange(false);
      setQuery("");
    },
    [config, onOpenChange]
  );

  const handleOpenChange = useCallback(
    (open: boolean) => {
      onOpenChange(open);
      if (!open) {
        setQuery("");
        setResults([]);
        setCommands([]);
        setActionContext(null);
      }
    },
    [onOpenChange]
  );

  useEffect(() => {
    if (open) {
      setTimeout(() => inputRef.current?.focus(), 0);
    }
  }, [open]);

  const showZeroState = query.length === 0;
  const showResults = query.length >= 2;
  const isCommandSearch = query.startsWith(">");

  const handleKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      if (e.key === "Backspace" && query === "" && actionContext) {
        e.preventDefault();
        setActionContext(null);
      }
    },
    [query, actionContext]
  );

  const getIcon = (iconName: string) => icons[iconName] || Home;

  return (
    <AnimatePresence>
      {open && (
        <>
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.15 }}
            className={cn(
              "fixed inset-0 z-50 bg-black/50 backdrop-blur-sm",
              config.classNames?.backdrop
            )}
            onClick={() => handleOpenChange(false)}
          />

          <motion.div
            initial={{ opacity: 0, scale: 0.95, y: -20 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.95, y: -20 }}
            transition={{ type: "spring", damping: 25, stiffness: 400 }}
            className="fixed left-1/2 top-[15%] z-50 w-full max-w-2xl -translate-x-1/2 px-4"
          >
            <Command
              className={cn(
                "rounded-2xl border border-gray-200 bg-white shadow-2xl overflow-hidden dark:border-gray-700 dark:bg-gray-900",
                config.classNames?.dialog
              )}
              shouldFilter={false}
            >
              <div className="flex items-center gap-4 border-b border-gray-200 px-6 py-2 dark:border-gray-700">
                <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-blue-100 dark:bg-blue-900">
                  {isLoading ? (
                    <Loader2 className="h-5 w-5 text-blue-600 animate-spin dark:text-blue-400" />
                  ) : actionContext ? (
                    <Zap className="h-5 w-5 text-blue-600 dark:text-blue-400" />
                  ) : (
                    <Search className="h-5 w-5 text-blue-600 dark:text-blue-400" />
                  )}
                </div>
                {actionContext && (
                  <ActionChip
                    action={actionContext}
                    actions={actions}
                    icons={icons}
                    onRemove={() => setActionContext(null)}
                  />
                )}
                <Command.Input
                  ref={inputRef}
                  value={query}
                  onValueChange={setQuery}
                  onKeyDown={handleKeyDown}
                  placeholder={
                    isCommandSearch
                      ? "Type a command..."
                      : actionContext
                        ? `Select target for ${actions[actionContext.action.toLowerCase()]?.label ?? actionContext.action}...`
                        : config.placeholder ?? "Search or type > for commands"
                  }
                  className={cn(
                    "h-14 flex-1 bg-transparent text-lg outline-none placeholder:text-gray-400",
                    config.classNames?.input
                  )}
                />
                <kbd className="hidden sm:inline-flex h-6 items-center gap-1 rounded-lg border border-gray-200 bg-gray-50 px-2 font-mono text-xs text-gray-500 dark:border-gray-600 dark:bg-gray-800">
                  ESC
                </kbd>
              </div>

              <Command.List className={cn("max-h-[400px] overflow-y-auto p-3", config.classNames?.list)}>
                {showZeroState && suggestions && (
                  <>
                    {suggestions.quick_actions.length > 0 && (
                      <Command.Group heading="Quick Actions">
                        {suggestions.quick_actions.slice(0, 4).map((cmd) => (
                          <CommandItem
                            key={cmd.id}
                            command={cmd}
                            icons={icons}
                            onSelect={() => handleSelect(cmd)}
                            className={config.classNames?.item}
                          />
                        ))}
                      </Command.Group>
                    )}

                    {suggestions.recent.length > 0 && (
                      <Command.Group heading="Recent">
                        {suggestions.recent.map((item) => (
                          <ResultItem
                            key={item.id}
                            result={item}
                            icons={icons}
                            onSelect={() => handleSelect(item)}
                            onDeepPathSelect={(path) => handleDeepPathSelect(item.href, path)}
                            className={config.classNames?.item}
                          />
                        ))}
                      </Command.Group>
                    )}

                    {suggestions.suggested.length > 0 && (
                      <Command.Group heading="Suggested">
                        {suggestions.suggested.map((item) => (
                          <ResultItem
                            key={item.id}
                            result={item}
                            icons={icons}
                            onSelect={() => handleSelect(item)}
                            onDeepPathSelect={(path) => handleDeepPathSelect(item.href, path)}
                            className={config.classNames?.item}
                          />
                        ))}
                      </Command.Group>
                    )}
                  </>
                )}

                {showResults && (
                  <>
                    {commands.filter((c) => (c.score ?? 0) >= 0.8).length > 0 && (
                      <Command.Group heading="Quick Actions">
                        {commands
                          .filter((c) => (c.score ?? 0) >= 0.8)
                          .map((cmd) => (
                            <CommandItem
                              key={cmd.id}
                              command={cmd}
                              icons={icons}
                              onSelect={() => handleSelect(cmd)}
                              highlighted
                              className={config.classNames?.item}
                            />
                          ))}
                      </Command.Group>
                    )}

                    {results.length > 0 && (
                      <Command.Group heading="Results">
                        {results.map((item) => (
                          <ResultItem
                            key={item.id}
                            result={item}
                            icons={icons}
                            onSelect={() => handleSelect(item)}
                            onDeepPathSelect={(path) => handleDeepPathSelect(item.href, path)}
                            className={config.classNames?.item}
                          />
                        ))}
                      </Command.Group>
                    )}

                    {commands.filter((c) => (c.score ?? 0) < 0.8 && (c.score ?? 0) > 0).length > 0 && (
                      <Command.Group heading="More Actions">
                        {commands
                          .filter((c) => (c.score ?? 0) < 0.8 && (c.score ?? 0) > 0)
                          .map((cmd) => (
                            <CommandItem
                              key={cmd.id}
                              command={cmd}
                              icons={icons}
                              onSelect={() => handleSelect(cmd)}
                              className={config.classNames?.item}
                            />
                          ))}
                      </Command.Group>
                    )}

                    {results.length === 0 && commands.length === 0 && !isLoading && (
                      <Command.Empty className="py-6 text-center text-sm text-gray-500">
                        No results found for "{query}"
                      </Command.Empty>
                    )}
                  </>
                )}

                {query.length === 1 && (
                  <div className="py-6 text-center text-sm text-gray-500">Keep typing to search...</div>
                )}
              </Command.List>

              <div
                className={cn(
                  "flex items-center justify-between border-t border-gray-200 bg-gray-50 px-6 py-3 text-xs text-gray-500 dark:border-gray-700 dark:bg-gray-800",
                  config.classNames?.footer
                )}
              >
                <div className="flex items-center gap-5">
                  <span className="flex items-center gap-1.5">
                    <kbd className="rounded border border-gray-300 bg-white px-1.5 py-0.5 dark:border-gray-600 dark:bg-gray-700">
                      ↑↓
                    </kbd>
                    <span>navigate</span>
                  </span>
                  <span className="flex items-center gap-1.5">
                    <kbd
                      className={cn(
                        "rounded border px-1.5 py-0.5",
                        actionContext
                          ? "border-blue-500 bg-blue-100 text-blue-600 dark:bg-blue-900 dark:text-blue-400"
                          : "border-gray-300 bg-white dark:border-gray-600 dark:bg-gray-700"
                      )}
                    >
                      ↵
                    </kbd>
                    <span className={actionContext ? "text-blue-600 font-medium dark:text-blue-400" : ""}>
                      {actionContext ? actions[actionContext.action.toLowerCase()]?.label ?? actionContext.action : "select"}
                    </span>
                  </span>
                  {!actionContext && (
                    <span className="flex items-center gap-1.5">
                      <kbd className="rounded border border-gray-300 bg-white px-1.5 py-0.5 font-mono dark:border-gray-600 dark:bg-gray-700">
                        &gt;
                      </kbd>
                      <span>commands</span>
                    </span>
                  )}
                </div>
                <span className="flex items-center gap-1.5 text-blue-600 font-medium dark:text-blue-400">
                  <Sparkles className="h-3.5 w-3.5" />
                  Smart Launcher
                </span>
              </div>
            </Command>
          </motion.div>
        </>
      )}
    </AnimatePresence>
  );
}

function ResultItem({
  result,
  icons,
  onSelect,
  onDeepPathSelect,
  className,
}: {
  result: SearchResult;
  icons: Record<string, React.ComponentType<{ className?: string }>>;
  onSelect: () => void;
  onDeepPathSelect?: (path: string) => void;
  className?: string;
}) {
  const Icon = icons[result.icon] || Home;
  const [expanded, setExpanded] = useState(false);
  const hasDeepPaths = result.deep_paths && result.deep_paths.length > 0;

  return (
    <div className="group">
      <Command.Item
        value={result.id}
        onSelect={onSelect}
        className={cn(
          "flex cursor-pointer items-center gap-3 rounded-xl px-3 py-2.5",
          "aria-selected:bg-blue-50 aria-selected:text-blue-600 dark:aria-selected:bg-blue-900/30",
          "transition-colors",
          className
        )}
      >
        <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-gray-100 dark:bg-gray-800">
          <Icon className="h-4 w-4" />
        </div>
        <div className="flex-1 overflow-hidden">
          <div className="font-medium truncate">{result.title}</div>
          <div className="flex items-center gap-2">
            {result.subtitle && <span className="text-sm text-gray-500 truncate">{result.subtitle}</span>}
            {result.context_hint && <span className="text-xs text-blue-500 truncate">{result.context_hint}</span>}
          </div>
        </div>
        <div className="flex items-center gap-2">
          {result.match_reason && <span className="text-xs text-gray-400 capitalize">{result.match_reason}</span>}
          {hasDeepPaths && (
            <button
              onClick={(e) => {
                e.stopPropagation();
                setExpanded(!expanded);
              }}
              className="flex h-6 w-6 items-center justify-center rounded-md hover:bg-gray-200 transition-colors dark:hover:bg-gray-700"
            >
              <ChevronRight className={cn("h-4 w-4 text-gray-400 transition-transform", expanded && "rotate-90")} />
            </button>
          )}
          <ArrowRight className="h-4 w-4 text-gray-400 opacity-0 group-aria-selected:opacity-100" />
        </div>
      </Command.Item>

      {expanded && hasDeepPaths && (
        <div className="ml-12 mb-2 flex flex-wrap gap-1.5 pl-3">
          {result.deep_paths!.slice(0, 4).map((path) => {
            const PathIcon = icons[path.icon] || ArrowRight;
            return (
              <button
                key={path.path}
                onClick={() => onDeepPathSelect?.(path.path)}
                className={cn(
                  "flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs",
                  "bg-gray-100 hover:bg-blue-50 transition-colors dark:bg-gray-800 dark:hover:bg-blue-900/30",
                  path.is_action && "border border-blue-200 text-blue-600 dark:border-blue-800"
                )}
              >
                <PathIcon className="h-3 w-3" />
                {path.label}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}

function CommandItem({
  command,
  icons,
  onSelect,
  highlighted = false,
  className,
}: {
  command: LauncherCommand;
  icons: Record<string, React.ComponentType<{ className?: string }>>;
  onSelect: () => void;
  highlighted?: boolean;
  className?: string;
}) {
  const Icon = icons[command.icon] || CommandIcon;

  return (
    <Command.Item
      value={command.id}
      onSelect={onSelect}
      className={cn(
        "flex cursor-pointer items-center gap-3 rounded-xl px-3 py-2.5",
        "aria-selected:bg-blue-50 aria-selected:text-blue-600 dark:aria-selected:bg-blue-900/30",
        "transition-colors",
        highlighted && "bg-blue-50/50 border border-blue-200 dark:bg-blue-900/20 dark:border-blue-800",
        className
      )}
    >
      <div
        className={cn(
          "flex h-9 w-9 items-center justify-center rounded-lg",
          highlighted ? "bg-blue-600 text-white" : "bg-blue-100 text-blue-600 dark:bg-blue-900 dark:text-blue-400"
        )}
      >
        <Icon className="h-4 w-4" />
      </div>
      <div className="flex-1 overflow-hidden">
        <div className="font-medium">{command.label}</div>
        <div className="text-sm text-gray-500 truncate">{command.description}</div>
      </div>
      {command.shortcut && (
        <kbd className="hidden sm:inline-flex h-5 items-center rounded border border-gray-200 bg-gray-50 px-1.5 font-mono text-[10px] dark:border-gray-600 dark:bg-gray-800">
          {command.shortcut}
        </kbd>
      )}
    </Command.Item>
  );
}

function ActionChip({
  action,
  actions,
  icons,
  onRemove,
}: {
  action: ActionContext;
  actions: Record<string, { label: string; icon: string; color: string }>;
  icons: Record<string, React.ComponentType<{ className?: string }>>;
  onRemove: () => void;
}) {
  const meta = actions[action.action.toLowerCase()];
  const Icon = meta ? icons[meta.icon] : Zap;
  const label = meta?.label ?? action.action;
  const color = meta?.color ?? "bg-blue-600";

  return (
    <motion.div
      initial={{ scale: 0.8, opacity: 0 }}
      animate={{ scale: 1, opacity: 1 }}
      exit={{ scale: 0.8, opacity: 0 }}
      className={cn("flex items-center gap-1.5 rounded-full pl-2.5 pr-1.5 py-1", color, "text-white text-sm font-medium shadow-sm")}
    >
      {Icon && <Icon className="h-3.5 w-3.5" />}
      <span>{label}</span>
      {action.payload && <span className="text-white/70 truncate max-w-[100px]">: {action.payload}</span>}
      <button
        onClick={(e) => {
          e.stopPropagation();
          onRemove();
        }}
        className="ml-0.5 flex h-5 w-5 items-center justify-center rounded-full hover:bg-white/20 transition-colors"
      >
        <X className="h-3 w-3" />
      </button>
    </motion.div>
  );
}

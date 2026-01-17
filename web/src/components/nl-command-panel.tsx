"use client";

import { useState, useRef, useEffect, useCallback } from "react";
import { motion, AnimatePresence } from "framer-motion";
import {
  Sparkles,
  Loader2,
  CheckCircle,
  XCircle,
  AlertTriangle,
  Play,
  RotateCcw,
  FileText,
} from "lucide-react";
import { cn } from "../utils";

export type StepStatus = "pending" | "in_progress" | "complete" | "failed";

export interface ActionStep {
  action_id: string;
  action_name: string;
  params: Record<string, unknown>;
  depends_on?: number[];
}

export interface ActionPlan {
  steps: ActionStep[];
}

export interface ParsedCommand {
  interpretation: string;
  plan: ActionPlan;
  warnings?: string[];
  confidence: number;
}

export interface StepProgress {
  step_index: number;
  action_id: string;
  action_name: string;
  status: StepStatus;
  message?: string;
  result?: unknown;
}

export interface NlCommandConfig {
  endpoint: string;
  scopeId?: string;
  scopeParam?: string;
  placeholder?: string;
  parseEndpoint?: string;
  executeEndpoint?: string;
  getStepIcon?: (actionId: string) => React.ComponentType<{ className?: string }>;
  generateTitle?: (interpretation: string, steps: ActionStep[]) => string;
  extractParams?: (steps: ActionStep[]) => ExtractedParam[];
}

export interface ExtractedParam {
  label: string;
  value: string;
  color: "blue" | "green" | "purple" | "amber";
}

export interface NlCommandPanelProps {
  config: NlCommandConfig;
  context?: Record<string, unknown>;
  onClose: () => void;
  initialQuery?: string;
  onExecutionComplete?: (results: StepProgress[]) => void;
}

type CommandState = "idle" | "parsing" | "preview" | "executing" | "complete" | "error";

export function NlCommandPanel({
  config,
  context = {},
  onClose,
  initialQuery,
  onExecutionComplete,
}: NlCommandPanelProps) {
  const [input, setInput] = useState(initialQuery || "");
  const [state, setState] = useState<CommandState>("idle");
  const [parsedCommand, setParsedCommand] = useState<ParsedCommand | null>(null);
  const [stepProgress, setStepProgress] = useState<StepProgress[]>([]);
  const [error, setError] = useState<string | null>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const hasAutoSubmitted = useRef(false);

  const canExecute = state === "preview";
  const isLoading = state === "parsing" || state === "executing";

  const buildUrl = useCallback(
    (path: string) => {
      const url = new URL(path, window.location.origin);
      if (config.scopeId && config.scopeParam) {
        url.searchParams.set(config.scopeParam, config.scopeId);
      }
      return url.toString();
    },
    [config.scopeId, config.scopeParam]
  );

  const parse = useCallback(
    async (command: string) => {
      setState("parsing");
      setError(null);

      try {
        const endpoint = config.parseEndpoint || `${config.endpoint}/nlu/parse`;
        const res = await fetch(buildUrl(endpoint), {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ command, context }),
        });

        if (!res.ok) {
          throw new Error("Failed to parse command");
        }

        const data: ParsedCommand = await res.json();
        setParsedCommand(data);
        setStepProgress(
          data.plan.steps.map((step, idx) => ({
            step_index: idx,
            action_id: step.action_id,
            action_name: step.action_name,
            status: "pending" as StepStatus,
          }))
        );
        setState("preview");
      } catch (e) {
        setError(e instanceof Error ? e.message : "Unknown error");
        setState("error");
      }
    },
    [buildUrl, config.endpoint, config.parseEndpoint, context]
  );

  const execute = useCallback(async () => {
    if (!parsedCommand) return;

    setState("executing");

    try {
      const endpoint = config.executeEndpoint || `${config.endpoint}/nlu/execute`;
      const res = await fetch(buildUrl(endpoint), {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          plan: parsedCommand.plan,
          context,
        }),
      });

      if (!res.ok) {
        throw new Error("Execution failed");
      }

      const reader = res.body?.getReader();
      if (!reader) {
        const result = await res.json();
        const finalProgress = result.steps || stepProgress.map((s) => ({ ...s, status: "complete" }));
        setStepProgress(finalProgress);
        setState("complete");
        onExecutionComplete?.(finalProgress);
        return;
      }

      const decoder = new TextDecoder();
      let buffer = "";

      while (true) {
        const { done, value } = await reader.read();
        if (done) break;

        buffer += decoder.decode(value, { stream: true });
        const lines = buffer.split("\n");
        buffer = lines.pop() || "";

        for (const line of lines) {
          if (line.startsWith("data: ")) {
            try {
              const update = JSON.parse(line.slice(6));
              if (update.step_index !== undefined) {
                setStepProgress((prev) =>
                  prev.map((s, idx) =>
                    idx === update.step_index ? { ...s, ...update } : s
                  )
                );
              }
            } catch {
              // Ignore parse errors
            }
          }
        }
      }

      setState("complete");
      onExecutionComplete?.(stepProgress);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Execution failed");
      setState("error");
    }
  }, [buildUrl, config.endpoint, config.executeEndpoint, context, onExecutionComplete, parsedCommand, stepProgress]);

  const reset = useCallback(() => {
    setState("idle");
    setParsedCommand(null);
    setStepProgress([]);
    setError(null);
  }, []);

  useEffect(() => {
    textareaRef.current?.focus();
  }, []);

  useEffect(() => {
    if (initialQuery && config.scopeId && !hasAutoSubmitted.current && state === "idle") {
      hasAutoSubmitted.current = true;
      parse(initialQuery);
    }
  }, [initialQuery, config.scopeId, state, parse]);

  useEffect(() => {
    if (textareaRef.current) {
      textareaRef.current.style.height = "auto";
      textareaRef.current.style.height = `${textareaRef.current.scrollHeight}px`;
    }
  }, [input]);

  const handleSubmit = () => {
    if (input.trim() && config.scopeId) {
      parse(input.trim());
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      if (state === "idle") {
        handleSubmit();
      } else if (canExecute) {
        execute();
      }
    }
    if (e.key === "Escape") {
      if (state !== "idle") {
        reset();
        setInput("");
      } else {
        onClose();
      }
    }
  };

  const handleReset = () => {
    reset();
    setInput("");
    textareaRef.current?.focus();
  };

  const showExecutionView = state === "preview" || state === "executing" || state === "complete";

  const extractedParams = parsedCommand && config.extractParams
    ? config.extractParams(parsedCommand.plan.steps)
    : [];

  const title = parsedCommand && config.generateTitle
    ? config.generateTitle(parsedCommand.interpretation, parsedCommand.plan.steps)
    : parsedCommand?.interpretation || "";

  return (
    <div className="flex flex-col h-full">
      <AnimatePresence mode="wait">
        {!showExecutionView ? (
          <motion.div
            key="input-view"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="flex flex-col h-full"
          >
            <div className="flex items-start gap-4 border-b border-gray-200 dark:border-gray-700 px-6 py-4">
              <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-gradient-to-br from-purple-500/20 to-blue-500/20">
                {isLoading ? (
                  <Loader2 className="h-5 w-5 text-purple-500 animate-spin" />
                ) : (
                  <Sparkles className="h-5 w-5 text-purple-500" />
                )}
              </div>
              <div className="flex-1">
                <textarea
                  ref={textareaRef}
                  value={input}
                  onChange={(e) => setInput(e.target.value)}
                  onKeyDown={handleKeyDown}
                  placeholder={config.placeholder || "Describe what you want to do..."}
                  className="w-full bg-transparent text-lg outline-none resize-none placeholder:text-gray-400 min-h-[56px]"
                  rows={1}
                  disabled={state !== "idle"}
                />
                <p className="text-xs text-gray-500 mt-1">
                  {state === "idle" ? (
                    "Type a natural language command"
                  ) : state === "parsing" ? (
                    "Understanding your command..."
                  ) : state === "error" ? (
                    "Something went wrong. Try again."
                  ) : null}
                </p>
              </div>
              {state === "idle" && input.trim() && (
                <button
                  onClick={handleSubmit}
                  className="flex h-10 items-center gap-2 rounded-xl bg-purple-600 px-4 text-sm font-medium text-white hover:bg-purple-700 transition-colors"
                >
                  <Sparkles className="h-4 w-4" />
                  Parse
                </button>
              )}
            </div>

            <div className="flex-1 overflow-y-auto p-6">
              {state === "idle" && (
                <div className="text-center py-12">
                  <div className="inline-flex h-16 w-16 items-center justify-center rounded-2xl bg-gradient-to-br from-purple-500/10 to-blue-500/10 mb-4">
                    <Sparkles className="h-8 w-8 text-purple-500" />
                  </div>
                  <h3 className="text-lg font-semibold mb-2">AI Commands</h3>
                  <p className="text-sm text-gray-500 max-w-md mx-auto">
                    Type natural language commands and I&apos;ll figure out what actions to take.
                  </p>
                </div>
              )}

              {state === "parsing" && (
                <div className="text-center py-12">
                  <Loader2 className="h-12 w-12 text-purple-500 animate-spin mx-auto mb-4" />
                  <p className="text-gray-500">Parsing your command...</p>
                </div>
              )}

              {state === "error" && error && (
                <div className="text-center py-12">
                  <div className="inline-flex h-16 w-16 items-center justify-center rounded-2xl bg-red-100 dark:bg-red-950/30 mb-4">
                    <XCircle className="h-8 w-8 text-red-500" />
                  </div>
                  <h3 className="text-lg font-semibold mb-2">Something went wrong</h3>
                  <p className="text-sm text-gray-500 max-w-md mx-auto mb-4">{error}</p>
                  <button
                    onClick={handleReset}
                    className="inline-flex items-center gap-2 text-sm text-purple-600 hover:underline"
                  >
                    <RotateCcw className="h-4 w-4" />
                    Try again
                  </button>
                </div>
              )}
            </div>
          </motion.div>
        ) : (
          <motion.div
            key="execution-view"
            initial={{ opacity: 0, y: 20 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -20 }}
            className="flex flex-col h-full"
          >
            <div className="flex items-start gap-4 border-b border-gray-200 dark:border-gray-700 px-6 py-4">
              <div className="flex h-12 w-12 items-center justify-center rounded-xl bg-gradient-to-br from-purple-500/20 to-blue-500/20">
                {state === "executing" ? (
                  <Loader2 className="h-6 w-6 text-purple-500 animate-spin" />
                ) : state === "complete" ? (
                  <CheckCircle className="h-6 w-6 text-green-500" />
                ) : (
                  <Sparkles className="h-6 w-6 text-purple-500" />
                )}
              </div>
              <div className="flex-1 min-w-0">
                <h2 className="text-lg font-semibold truncate">{title}</h2>
                <p className="text-sm text-gray-500">
                  {state === "preview"
                    ? "Review and execute"
                    : state === "executing"
                    ? "Executing actions..."
                    : "Complete"}
                </p>
              </div>
              <div className="flex gap-2">
                {canExecute && (
                  <button
                    onClick={execute}
                    className="flex h-10 items-center gap-2 rounded-xl bg-green-600 px-4 text-sm font-medium text-white hover:bg-green-700 transition-colors"
                  >
                    <Play className="h-4 w-4" />
                    Execute
                  </button>
                )}
                <button
                  onClick={handleReset}
                  className="flex h-10 w-10 items-center justify-center rounded-xl bg-gray-100 dark:bg-gray-800 hover:bg-gray-200 dark:hover:bg-gray-700 transition-colors"
                  title="Start over"
                >
                  <RotateCcw className="h-4 w-4" />
                </button>
              </div>
            </div>

            <div className="flex-1 overflow-y-auto p-6 space-y-6">
              <div className="rounded-xl bg-purple-100/50 dark:bg-purple-950/30 p-4">
                <p className="text-sm text-purple-900 dark:text-purple-100 font-medium">
                  {parsedCommand?.interpretation}
                </p>
              </div>

              {extractedParams.length > 0 && (
                <div className="flex flex-wrap gap-2">
                  {extractedParams.map((param, idx) => (
                    <div
                      key={idx}
                      className={cn(
                        "inline-flex items-center gap-2 rounded-full px-3 py-1.5 text-sm font-medium border",
                        param.color === "blue" && "bg-blue-50 dark:bg-blue-950/40 text-blue-700 dark:text-blue-300 border-blue-200 dark:border-blue-800",
                        param.color === "green" && "bg-green-50 dark:bg-green-950/40 text-green-700 dark:text-green-300 border-green-200 dark:border-green-800",
                        param.color === "purple" && "bg-purple-50 dark:bg-purple-950/40 text-purple-700 dark:text-purple-300 border-purple-200 dark:border-purple-800",
                        param.color === "amber" && "bg-amber-50 dark:bg-amber-950/40 text-amber-700 dark:text-amber-300 border-amber-200 dark:border-amber-800"
                      )}
                    >
                      <span className="w-1.5 h-1.5 rounded-full bg-current opacity-60" />
                      <span className="text-xs opacity-70">{param.label}</span>
                      <span>{param.value}</span>
                    </div>
                  ))}
                </div>
              )}

              {parsedCommand?.warnings && parsedCommand.warnings.length > 0 && (
                <div className="rounded-xl bg-amber-50 dark:bg-amber-950/30 border border-amber-200 dark:border-amber-800 p-4">
                  <div className="flex items-start gap-3">
                    <AlertTriangle className="h-5 w-5 text-amber-600 dark:text-amber-400 shrink-0 mt-0.5" />
                    <div className="space-y-1">
                      {parsedCommand.warnings.map((warning, idx) => (
                        <p key={idx} className="text-sm text-amber-900 dark:text-amber-100">
                          {warning}
                        </p>
                      ))}
                    </div>
                  </div>
                </div>
              )}

              <div className="space-y-3">
                <h4 className="text-xs font-semibold text-gray-500 uppercase tracking-wider">
                  Action Plan ({stepProgress.length} step{stepProgress.length !== 1 ? "s" : ""})
                </h4>
                <div className="space-y-2">
                  {stepProgress.map((step, idx) => (
                    <ExecutionStepCard
                      key={idx}
                      step={step}
                      icon={config.getStepIcon?.(step.action_id)}
                    />
                  ))}
                </div>
              </div>
            </div>
          </motion.div>
        )}
      </AnimatePresence>

      <div className="flex items-center justify-between border-t border-gray-200 dark:border-gray-700 bg-gray-50 dark:bg-gray-800/50 px-6 py-3 text-xs text-gray-500">
        <div className="flex items-center gap-4">
          <span className="flex items-center gap-1.5">
            <kbd className="rounded-md border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-700 px-1.5 py-0.5">
              ↵
            </kbd>
            <span>{canExecute ? "execute" : showExecutionView ? "—" : "parse"}</span>
          </span>
          <span className="flex items-center gap-1.5">
            <kbd className="rounded-md border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-700 px-1.5 py-0.5">
              ESC
            </kbd>
            <span>{state === "idle" ? "close" : "reset"}</span>
          </span>
        </div>
        <span className="flex items-center gap-1.5 text-purple-500 font-medium">
          <Sparkles className="h-3.5 w-3.5" />
          AI Commands
        </span>
      </div>
    </div>
  );
}

interface ExecutionStepCardProps {
  step: StepProgress;
  icon?: React.ComponentType<{ className?: string }>;
}

function ExecutionStepCard({ step, icon: Icon = FileText }: ExecutionStepCardProps) {
  return (
    <div
      className={cn(
        "flex items-center gap-3 rounded-xl p-4 transition-all",
        step.status === "pending" && "bg-gray-100 dark:bg-gray-800/40",
        step.status === "in_progress" && "bg-blue-50 dark:bg-blue-950/40 border border-blue-200 dark:border-blue-800",
        step.status === "complete" && "bg-green-50 dark:bg-green-950/40 border border-green-200 dark:border-green-800",
        step.status === "failed" && "bg-red-50 dark:bg-red-950/40 border border-red-200 dark:border-red-800"
      )}
    >
      <div
        className={cn(
          "flex h-9 w-9 items-center justify-center rounded-lg shrink-0",
          step.status === "pending" && "bg-gray-200 dark:bg-gray-700",
          step.status === "in_progress" && "bg-blue-500",
          step.status === "complete" && "bg-green-500",
          step.status === "failed" && "bg-red-500"
        )}
      >
        {step.status === "pending" && (
          <span className="text-sm font-medium text-gray-500">{step.step_index + 1}</span>
        )}
        {step.status === "in_progress" && <Loader2 className="h-4 w-4 text-white animate-spin" />}
        {step.status === "complete" && <CheckCircle className="h-4 w-4 text-white" />}
        {step.status === "failed" && <XCircle className="h-4 w-4 text-white" />}
      </div>

      <div className="flex-1 min-w-0">
        <p
          className={cn(
            "font-medium",
            step.status === "pending" && "text-gray-500",
            step.status === "in_progress" && "text-blue-900 dark:text-blue-100",
            step.status === "complete" && "text-green-900 dark:text-green-100",
            step.status === "failed" && "text-red-900 dark:text-red-100"
          )}
        >
          {step.action_name}
        </p>
        {step.message && <p className="text-xs text-gray-500 mt-0.5">{step.message}</p>}
      </div>

      <Icon
        className={cn(
          "h-5 w-5 shrink-0",
          step.status === "pending" && "text-gray-400",
          step.status === "in_progress" && "text-blue-400",
          step.status === "complete" && "text-green-400",
          step.status === "failed" && "text-red-400"
        )}
      />
    </div>
  );
}

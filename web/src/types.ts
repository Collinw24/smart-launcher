export interface DeepPath {
  label: string;
  icon: string;
  path: string;
  is_action?: boolean;
}

export interface SearchResult {
  id: string;
  type: string;
  title: string;
  subtitle?: string;
  icon: string;
  href: string;
  score: number;
  match_reason?: string;
  deep_paths?: DeepPath[];
  context_hint?: string;
}

export interface LauncherCommand {
  id: string;
  label: string;
  description: string;
  icon: string;
  keywords?: string[];
  shortcut?: string;
  href: string;
  category?: string;
  score?: number;
}

export interface ActionContext {
  action: string;
  payload?: string;
  target_entity?: string;
}

export interface SearchResponse {
  results: SearchResult[];
  commands: LauncherCommand[];
  meta: {
    query: string;
    duration_ms: number;
    total: number;
    personalized: boolean;
  };
  action_context?: ActionContext;
}

export interface SuggestionsResponse {
  recent: SearchResult[];
  suggested: SearchResult[];
  quick_actions: LauncherCommand[];
}

export interface SmartLauncherConfig {
  endpoint: string;
  scopeId?: string;
  scopeParam?: string;
  placeholder?: string;
  onNavigate: (href: string) => void;
  onSelect?: (item: SearchResult | LauncherCommand) => void;
  classNames?: {
    backdrop?: string;
    dialog?: string;
    input?: string;
    list?: string;
    item?: string;
    footer?: string;
  };
  icons?: Record<string, React.ComponentType<{ className?: string }>>;
  actions?: Record<string, { label: string; icon: string; color: string }>;
}

import { useCallback, useEffect, useRef, useState } from "react";
import type { SearchResult } from "./types";

type PrefetchMessage =
  | { type: "prefetch_results"; source_entity: string; results: SearchResult[] }
  | { type: "connected"; session_id: string }
  | { type: "pong" };

type ClientMessage =
  | { type: "entity_accessed"; entity_type: string; entity_id: string; scope_id: string }
  | { type: "ping" };

interface PrefetchCache {
  [key: string]: {
    results: SearchResult[];
    timestamp: number;
  };
}

const CACHE_TTL_MS = 5 * 60 * 1000; // 5 minutes
const PING_INTERVAL_MS = 30 * 1000; // 30 seconds
const RECONNECT_DELAY_MS = 3000; // 3 seconds

export function usePrefetch(endpoint: string, scopeId: string | undefined) {
  const wsRef = useRef<WebSocket | null>(null);
  const cacheRef = useRef<PrefetchCache>({});
  const pingIntervalRef = useRef<NodeJS.Timeout | null>(null);
  const reconnectTimeoutRef = useRef<NodeJS.Timeout | null>(null);
  const [isConnected, setIsConnected] = useState(false);

  const connect = useCallback(() => {
    if (!scopeId || wsRef.current?.readyState === WebSocket.OPEN) {
      return;
    }

    if (wsRef.current) {
      wsRef.current.close();
      wsRef.current = null;
    }

    const protocol = window.location.protocol === "https:" ? "wss:" : "ws:";
    const wsUrl = `${protocol}//${window.location.host}${endpoint}/ws`;

    try {
      const ws = new WebSocket(wsUrl);

      ws.onopen = () => {
        setIsConnected(true);

        pingIntervalRef.current = setInterval(() => {
          if (ws.readyState === WebSocket.OPEN) {
            const msg: ClientMessage = { type: "ping" };
            ws.send(JSON.stringify(msg));
          }
        }, PING_INTERVAL_MS);
      };

      ws.onmessage = (event) => {
        try {
          const message = JSON.parse(event.data) as PrefetchMessage;

          if (message.type === "prefetch_results") {
            cacheRef.current[message.source_entity] = {
              results: message.results,
              timestamp: Date.now(),
            };
          }
        } catch {
          // Ignore parse errors
        }
      };

      ws.onclose = () => {
        setIsConnected(false);

        if (pingIntervalRef.current) {
          clearInterval(pingIntervalRef.current);
          pingIntervalRef.current = null;
        }

        reconnectTimeoutRef.current = setTimeout(() => {
          connect();
        }, RECONNECT_DELAY_MS);
      };

      ws.onerror = () => {
        ws.close();
      };

      wsRef.current = ws;
    } catch {
      reconnectTimeoutRef.current = setTimeout(() => {
        connect();
      }, RECONNECT_DELAY_MS);
    }
  }, [endpoint, scopeId]);

  useEffect(() => {
    connect();

    return () => {
      if (wsRef.current) {
        wsRef.current.close();
        wsRef.current = null;
      }
      if (pingIntervalRef.current) {
        clearInterval(pingIntervalRef.current);
      }
      if (reconnectTimeoutRef.current) {
        clearTimeout(reconnectTimeoutRef.current);
      }
    };
  }, [connect]);

  const notifyAccess = useCallback(
    (entityType: string, entityId: string) => {
      if (!scopeId || wsRef.current?.readyState !== WebSocket.OPEN) {
        return;
      }

      const msg: ClientMessage = {
        type: "entity_accessed",
        entity_type: entityType,
        entity_id: entityId,
        scope_id: scopeId,
      };

      wsRef.current.send(JSON.stringify(msg));
    },
    [scopeId]
  );

  const getCached = useCallback((entityType: string, entityId: string): SearchResult[] | null => {
    const key = `${entityType}:${entityId}`;
    const cached = cacheRef.current[key];

    if (!cached) {
      return null;
    }

    if (Date.now() - cached.timestamp > CACHE_TTL_MS) {
      delete cacheRef.current[key];
      return null;
    }

    return cached.results;
  }, []);

  const getAllCached = useCallback((): SearchResult[] => {
    const now = Date.now();
    const results: SearchResult[] = [];

    for (const key of Object.keys(cacheRef.current)) {
      const cached = cacheRef.current[key];
      if (now - cached.timestamp <= CACHE_TTL_MS) {
        results.push(...cached.results);
      } else {
        delete cacheRef.current[key];
      }
    }

    const seen = new Set<string>();
    return results.filter((r) => {
      if (seen.has(r.id)) return false;
      seen.add(r.id);
      return true;
    });
  }, []);

  const clearCache = useCallback(() => {
    cacheRef.current = {};
  }, []);

  return {
    isConnected,
    notifyAccess,
    getCached,
    getAllCached,
    clearCache,
  };
}

import { isTauri } from "@tauri-apps/api/core";
import { useEffect, useMemo, useRef, useState } from "react";
import { searchHistory, type HistoryFilter, type HistoryPage } from "../../lib/history";

const empty: HistoryPage = { records: [], next: null };

export function useHistorySearch(filter: HistoryFilter, active: boolean, revision: number) {
  const available = isTauri();
  const [debounced, setDebounced] = useState(filter.search);
  const [retry, setRetry] = useState(0);
  const [result, setResult] = useState<{ key: string; page: HistoryPage; error?: string }>();
  const [nextError, setNextError] = useState<string>();
  const [fetching, setFetching] = useState(false);
  const pending = useRef(false);
  const request = useRef<object | null>(null);
  const cachedPage = useRef<{ key: string; page: HistoryPage } | null>(null);

  useEffect(() => {
    const timer = window.setTimeout(() => setDebounced(filter.search), 300);
    return () => window.clearTimeout(timer);
  }, [filter.search]);

  const delayed = filter.search !== debounced && filter.search !== "";
  const effectiveSearch = filter.search === "" ? "" : debounced;
  const criteria = useMemo(() => ({ ...filter, search: effectiveSearch }), [effectiveSearch, filter]);
  const key = JSON.stringify([criteria, revision, retry]);

  useEffect(() => {
    if (!active || !available || delayed) return;
    const token = {};
    request.current = token;
    pending.current = false;
    setFetching(false);
    setNextError(undefined);
    const endRequest = () => { if (request.current === token) request.current = null; };
    if (cachedPage.current?.key === key) {
      setResult(cachedPage.current);
      return endRequest;
    }
    cachedPage.current = null;
    pending.current = true;
    setResult(undefined);
    searchHistory(criteria, null).then(
      (page) => {
        if (request.current === token) {
          cachedPage.current = { key, page };
          setResult(cachedPage.current);
        }
      },
      (error: Error) => { if (request.current === token) setResult({ key, page: empty, error: error.message }); },
    ).finally(() => { if (request.current === token) pending.current = false; });
    return endRequest;
  }, [criteria, key, active, available, delayed]);

  const current = !delayed && result?.key === key ? result : undefined;
  async function loadMore() {
    const token = request.current;
    if (!token || pending.current || !current?.page.next) return;
    pending.current = true;
    setFetching(true);
    setNextError(undefined);
    try {
      const page = await searchHistory(criteria, current.page.next);
      if (request.current === token) {
        cachedPage.current = { key, page: { records: [...current.page.records, ...page.records], next: page.next } };
        setResult(cachedPage.current);
      }
    } catch (error) {
      if (request.current === token) setNextError(error instanceof Error ? error.message : "Could not load more activities.");
    } finally {
      if (request.current === token) {
        pending.current = false;
        setFetching(false);
      }
    }
  }

  return {
    available, loading: available && !current, records: current?.page.records ?? [],
    next: current?.page.next, error: current?.error, nextError: current ? nextError : undefined, fetching,
    loadMore, refresh: () => setRetry((count) => count + 1),
  };
}

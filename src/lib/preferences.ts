import { useEffect, useState } from "react";

export type Theme = "light" | "dark";

function readPreference(key: string) {
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}

function storePreference(key: string, value: string) {
  try {
    window.localStorage.setItem(key, value);
  } catch {
    // Keep the in-session preference when local storage is unavailable.
  }
}

export function useTheme() {
  const [preference, setPreference] = useState<Theme | null>(() => {
    const stored = readPreference("notehelena.theme");
    return stored === "light" || stored === "dark" ? stored : null;
  });
  const darkSystem = useMediaQuery("(prefers-color-scheme: dark)");
  const theme = preference ?? (darkSystem ? "dark" : "light");

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  function setTheme(value: Theme) {
    setPreference(value);
    storePreference("notehelena.theme", value);
  }

  return { theme, setTheme };
}

export function useSidebar() {
  const [preference, setPreference] = useState<boolean | null>(() => {
    const stored = readPreference("notehelena.sidebar");
    return stored === null ? null : stored === "collapsed";
  });
  const compact = useMediaQuery("(max-width: 850px)");
  const collapsed = preference ?? compact;

  function toggleSidebar() {
    setPreference(!collapsed);
    storePreference("notehelena.sidebar", collapsed ? "expanded" : "collapsed");
  }

  return { collapsed, toggleSidebar };
}

function useMediaQuery(query: string) {
  const [matches, setMatches] = useState(() => window.matchMedia(query).matches);

  useEffect(() => {
    const media = window.matchMedia(query);
    function update() { setMatches(media.matches); }
    update();
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, [query]);

  return matches;
}

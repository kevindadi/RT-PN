import { createContext, useContext, useMemo, useState, type ReactNode } from "react";
import type { Locale } from "./glossary";
import { MESSAGES, type Messages } from "./messages";
import { SUBVIEW_STRINGS, type SubviewStrings } from "./subviews";

interface I18nContextValue {
  locale: Locale;
  setLocale: (next: Locale) => void;
  toggleLocale: () => void;
  m: Messages;
  s: SubviewStrings;
  isZh: boolean;
}

const STORAGE_KEY = "rtpn.locale";

function detectInitialLocale(): Locale {
  try {
    const saved = window.localStorage.getItem(STORAGE_KEY);
    if (saved === "zh" || saved === "en") return saved;
  } catch {
    // Ignore storage access errors in restricted webviews.
  }
  return "zh";
}

const I18nContext = createContext<I18nContextValue>({
  locale: "zh",
  setLocale: () => undefined,
  toggleLocale: () => undefined,
  m: MESSAGES.zh,
  s: SUBVIEW_STRINGS.zh,
  isZh: true,
});

export function I18nProvider({ children }: { children: ReactNode }) {
  const [locale, setLocaleState] = useState<Locale>(detectInitialLocale);

  const setLocale = (next: Locale) => {
    setLocaleState(next);
    try {
      window.localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // Ignore storage access errors.
    }
  };

  const toggleLocale = () => setLocale(locale === "zh" ? "en" : "zh");

  const value = useMemo<I18nContextValue>(
    () => ({
      locale,
      setLocale,
      toggleLocale,
      m: MESSAGES[locale],
      s: SUBVIEW_STRINGS[locale],
      isZh: locale === "zh",
    }),
    [locale],
  );

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18nContextValue {
  return useContext(I18nContext);
}

// Translations. The source strings are English; a text with no translation is shown as is.
import { derived, writable } from "svelte/store";
import sk from "../locales/sk.json";

export type Locale = "en" | "sk";

const dictionaries: Record<Locale, Record<string, string>> = { en: {}, sk };

export function detectLocale(language: string): Locale {
  return language.toLowerCase().startsWith("sk") ? "sk" : "en";
}

export const locale = writable<Locale>(
  detectLocale(typeof navigator === "undefined" ? "en" : navigator.language),
);

/** In a template: `{$t(English text in quotes)}`. */
export const t = derived(
  locale,
  ($locale) => (text: string) => dictionaries[$locale][text] ?? text,
);

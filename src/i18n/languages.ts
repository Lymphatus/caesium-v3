export const SUPPORTED_LANGUAGES = [
  { key: 'en-US', label: 'English (United States)', fallbackFor: 'en' },
  { key: 'it-IT', label: 'Italiano', fallbackFor: 'it' },
] as const;
export const DEFAULT_LANGUAGE: Language = 'en-US';
export function isSupportedLanguage(language: unknown): language is Language {
  return SUPPORTED_LANGUAGES.find((lang) => lang.key === language) !== undefined;
}

export function languageFromLocale(tag: string | null): Language {
  if (tag === null) {
    return DEFAULT_LANGUAGE;
  }
  let language = SUPPORTED_LANGUAGES.find((lang) => lang.key.toLowerCase() === tag.toLowerCase())?.key;

  if (language === undefined) {
    language =
      SUPPORTED_LANGUAGES.find((l) => tag.split('-')[0].toLowerCase() === l.fallbackFor)?.key ?? DEFAULT_LANGUAGE;
  }

  return language;
}

export type Language = (typeof SUPPORTED_LANGUAGES)[number]['key'];

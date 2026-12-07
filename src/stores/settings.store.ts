import { create } from 'zustand/index';
import { load } from '@tauri-apps/plugin-store';
import { DIRECT_IMPORT_ACTION, POST_COMPRESSION_ACTION, THEME } from '@/types.ts';
import { subscribeWithSelector } from 'zustand/middleware';
import { app, path } from '@tauri-apps/api';
import { locale, platform } from '@tauri-apps/plugin-os';
import { clamp, setDocumentTheme } from '@/utils/utils.ts';
import { invokeBackend } from '@/utils/invoker.tsx';
import { isPermissionGranted, requestPermission } from '@tauri-apps/plugin-notification';
import { debug } from '@tauri-apps/plugin-log';
import { isSupportedLanguage, Language, languageFromLocale } from '@/i18n/languages.ts';

interface SettingsOptionsStore {
  theme: THEME;
  language: Language;
  checkUpdatesAtStartup: boolean;
  promptBeforeExit: boolean;
  skipMessagesAndDialogs: boolean;
  sendUsageData: boolean;
  importSubfolderOnInput: boolean;
  directImportAction: DIRECT_IMPORT_ACTION;
  postCompressionAction: POST_COMPRESSION_ACTION;
  threadsCount: number;
  threadsPriority: number;
  maxThreads: number;
  allowNotifications: boolean;

  setTheme: (theme: THEME) => void;
  setLanguage: (language: Language) => void;
  setCheckUpdatesAtStartup: (checkUpdatesAtStartup: boolean) => void;
  setPromptBeforeExit: (promptBeforeExit: boolean) => void;
  setSkipMessagesAndDialogs: (skipMessagesAndDialogs: boolean) => void;
  setSendUsageData: (sendUsageData: boolean) => void;
  setImportSubfolderOnInput: (importSubfolderOnInput: boolean) => void;
  setDirectImportAction: (directImportAction: DIRECT_IMPORT_ACTION) => void;
  setPostCompressionAction: (postCompressionAction: POST_COMPRESSION_ACTION) => void;
  setThreadsCount: (threadsCount: number) => void;
  setThreadsPriority: (threadsPriority: number) => void;
  setAllowNotifications: (allowNotifications: boolean) => void;
}

let configPath = 'settings.json';
if (platform() === 'windows') {
  const exeDir = await invokeBackend<string>('get_executable_dir');
  configPath = await path.join(exeDir, 'settings.json');
}

const settings = await load(configPath);
const preferences = (await settings.get<Partial<SettingsOptionsStore>>('settings')) || {};
const maxThreads = (await invokeBackend<number>('get_max_threads')) || 1;
const systemLanguage: Language = languageFromLocale(await locale());

const defaultOptions = {
  theme: THEME.SYSTEM,
  language: systemLanguage,
  checkUpdatesAtStartup: true,
  promptBeforeExit: false,
  skipMessagesAndDialogs: false,
  sendUsageData: true,
  importSubfolderOnInput: true,
  directImportAction: DIRECT_IMPORT_ACTION.IMPORT,
  postCompressionAction: POST_COMPRESSION_ACTION.NONE,
  threadsCount: Math.max(1, Math.floor(maxThreads / 2)),
  threadsPriority: 4,
  allowNotifications: false,
};

const useSettingsStore = create<SettingsOptionsStore>()(
  subscribeWithSelector((set) => ({
    ...defaultOptions,
    ...preferences,
    maxThreads: maxThreads,
    language: isSupportedLanguage(preferences.language) ? preferences.language : systemLanguage,
    threadsCount: normalizeThreadsCount(preferences.threadsCount),
    setTheme: (theme: THEME) => set({ theme }),
    setLanguage: (language: Language) => set({ language }),
    setCheckUpdatesAtStartup: (checkUpdatesAtStartup: boolean) => set({ checkUpdatesAtStartup }),
    setPromptBeforeExit: (promptBeforeExit: boolean) => set({ promptBeforeExit }),
    setSkipMessagesAndDialogs: (skipMessagesAndDialogs: boolean) => set({ skipMessagesAndDialogs }),
    setSendUsageData: (sendUsageData: boolean) => set({ sendUsageData }),
    setImportSubfolderOnInput: (importSubfolderOnInput: boolean) => set({ importSubfolderOnInput }),
    setDirectImportAction: (directImportAction: DIRECT_IMPORT_ACTION) => set({ directImportAction }),
    setPostCompressionAction: (postCompressionAction: POST_COMPRESSION_ACTION) => set({ postCompressionAction }),
    setThreadsCount: (threadsCount: number) => set({ threadsCount }),
    setThreadsPriority: (threadsPriority: number) => set({ threadsPriority }),
    setAllowNotifications: async (allowNotifications: boolean) => {
      if (!allowNotifications) {
        set({ allowNotifications: false });
        return;
      }

      const permissionGranted = await isPermissionGranted();
      await debug(String(permissionGranted));
      if (permissionGranted) {
        set({ allowNotifications: true });
        return;
      }
      if (!permissionGranted) {
        const permission = await requestPermission();
        await debug(String(permission));
        set({ allowNotifications: permission === 'granted' });
        return;
      }
      set({ allowNotifications: false });
    },
  })),
);

useSettingsStore.subscribe(async (state) => {
  const dataToSave = {
    theme: state.theme,
    language: state.language,
    checkUpdatesAtStartup: state.checkUpdatesAtStartup,
    promptBeforeExit: state.promptBeforeExit,
    skipMessagesAndDialogs: state.skipMessagesAndDialogs,
    sendUsageData: state.sendUsageData,
    importSubfolderOnInput: state.importSubfolderOnInput,
    directImportAction: state.directImportAction,
    postCompressionAction: state.postCompressionAction,
    threadsCount: state.threadsCount,
    threadsPriority: state.threadsPriority,
    allowNotifications: state.allowNotifications,
  };

  await settings.set('settings', dataToSave);
});

useSettingsStore.subscribe(
  (state) => state.theme,
  async (theme: THEME) => {
    if (theme === THEME.SYSTEM) {
      await app.setTheme(null);
      if (!window.matchMedia('(prefers-color-scheme: dark)').matches) {
        setDocumentTheme(THEME.LIGHT);
      } else {
        setDocumentTheme(THEME.DARK);
      }
    } else {
      if (theme === THEME.LIGHT) {
        setDocumentTheme(THEME.LIGHT);
        await app.setTheme('light');
      } else if (theme === THEME.DARK) {
        setDocumentTheme(THEME.DARK);
        await app.setTheme('dark');
      }
    }
  },
);

function normalizeThreadsCount(threadsCount: unknown): number {
  let threads = defaultOptions.threadsCount;
  if (typeof threadsCount === 'number' && Number.isFinite(threadsCount)) {
    threads = threadsCount;
  }
  return clamp(Math.floor(threads), 1, maxThreads);
}

export default useSettingsStore;

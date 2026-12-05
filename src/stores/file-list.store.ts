import { create } from 'zustand';
import { CImage, FileListPayload } from '@/types.ts';
import { createJSONStorage, persist, subscribeWithSelector } from 'zustand/middleware';
import { immer } from 'zustand/middleware/immer';
import useSettingsStore from '@/stores/settings.store.ts';
import useCompressionOptionsStore from '@/stores/compression-options.store.ts';
import useResizeOptionsStore from '@/stores/resize-options.store.ts';
import useOutputOptionsStore from '@/stores/output-options.store.ts';
import { execPostCompressionAction } from '@/services/post-compression-actions.ts';
import { invokeBackend } from '@/utils/invoker.tsx';
import useUIStore from '@/stores/ui.store.ts';
import { isAbsolute } from '@tauri-apps/api/path';
import { open } from '@tauri-apps/plugin-dialog';
import i18next from 'i18next';

export type SortDescriptor = { column: string; direction: 'ascending' | 'descending' };

interface FileListStore {
  fileList: CImage[];
  baseFolder: string | null;
  isImporting: boolean;
  currentPage: number;
  totalFiles: number;
  importProgress: number;
  isListLoading: boolean;
  selectedItems: string[];
  isCompressing: boolean;
  isCompressionPaused: boolean;
  isCompressionCancelling: boolean;
  compressionProgress: { current: number; total: number };
  currentSorting: SortDescriptor;

  totalPages: () => number;

  setIsImporting: (isImporting: boolean) => void;
  openPickerDialogs: (type: 'files' | 'folder') => Promise<void>;
  setFileList: (files: CImage[]) => void;
  setBaseFolder: (folder: string) => void;
  setCurrentPage: (page: number) => void;
  setTotalFiles: (totalFiles: number) => void;
  setImportProgress: (progress: number) => void;
  setIsListLoading: (isListLoading: boolean) => void;
  setSelectedItems: (items: string[]) => void;
  setIsCompressing: (isCompressing: boolean) => void;
  setIsCompressionPaused: (isCompressionPaused: boolean) => void;
  setIsCompressionCancelling: (isCompressionCancelling: boolean) => void;
  setCompressionProgress: (progress: { current: number; total: number }) => void;
  updateFile: (id: string, updatedData: Partial<CImage>) => void;
  setCurrentSorting: (sorting: SortDescriptor) => void;

  invokeCompress: (ids?: string[]) => Promise<void>;
  invokePauseCompression: () => void;
  invokeResumeCompression: () => void;
  invokeCancelCompression: () => void;
  updateList: (payload: FileListPayload) => void;
  filterList: (query: string) => void;
  finishCompression: () => void;
  removeItems: (ids: string[]) => Promise<void>;
  clearList: () => Promise<void>;
}

const useFileListStore = create<FileListStore>()(
  subscribeWithSelector(
    immer(
      persist(
        (set, get) => ({
          fileList: [],
          baseFolder: null,
          isImporting: false,
          currentPage: 1,
          totalFiles: 0,
          importProgress: 0,
          isListLoading: false,
          selectedItems: [],
          isCompressing: false,
          isCompressionPaused: false,
          isCompressionCancelling: false,
          compressionProgress: { current: 0, total: 0 },
          currentSorting: { column: 'filename', direction: 'ascending' },

          totalPages: () => Math.ceil(get().totalFiles / 50),

          openPickerDialogs: async (type: 'files' | 'folder') => {
            if (type === 'files') {
              await invokeBackend('open_import_files_dialog');
            } else {
              const recursive = useSettingsStore.getState().importSubfolderOnInput;
              await invokeBackend('open_import_folder_dialog', { recursive });
            }
          },
          setFileList: (files: CImage[]) => set({ fileList: files }),
          setBaseFolder: (folder: string) => set({ baseFolder: folder }),
          setIsImporting: (isImporting: boolean) => set({ isImporting }),
          setCurrentPage: (page: number) => set({ currentPage: page }),
          setTotalFiles: (totalFiles: number) => set({ totalFiles }),
          setImportProgress: (progress: number) => set({ importProgress: progress }),
          setIsListLoading: (isListLoading: boolean) => set({ isListLoading }),
          setSelectedItems: (items: string[]) => set({ selectedItems: items }),
          setIsCompressing: (isCompressing: boolean) => set({ isCompressing }),
          setIsCompressionCancelling: (isCompressionCancelling: boolean) => set({ isCompressionCancelling }),
          setIsCompressionPaused: (isCompressionPaused: boolean) => set({ isCompressionPaused }),
          setCompressionProgress: (progress: { current: number; total: number }) =>
            set({ compressionProgress: progress }),
          setCurrentSorting: (sorting: SortDescriptor) => set({ currentSorting: sorting }),
          filterList: async (query: string) => {
            set({ isListLoading: true });
            invokeBackend<FileListPayload>('filter_list', { query })
              .then((payload) => {
                useFileListStore.getState().updateList(payload);
                useFileListStore.getState().setCurrentPage(1);
              })
              .finally(() => set({ isListLoading: false }));
          },
          updateList: (payload: FileListPayload) => {
            const { files, base_folder, total_files } = payload;
            useFileListStore.getState().setFileList(files);
            useFileListStore.getState().setBaseFolder(base_folder);
            useFileListStore.getState().setTotalFiles(total_files);
            const totalPages = Math.ceil(total_files / 50);
            useFileListStore
              .getState()
              .setCurrentPage(totalPages === 0 ? 1 : Math.min(Math.max(1, get().currentPage), totalPages));
          },
          invokeCompress: async () => {
            if (get().isCompressing) {
              //TODO Return an error as this should never happen
              return;
            }
            set({ isCompressing: true });
            try {
              if (
                !useOutputOptionsStore.getState().sameFolderAsInput &&
                !(await isAbsolute(useOutputOptionsStore.getState().outputFolder))
              ) {
                const folder = await open({
                  directory: true,
                  multiple: false,
                  title: i18next.t('compression_options.output_options.select_output_folder_title'),
                });
                if (!folder) {
                  set({ isCompressing: false });
                  return;
                }
                useOutputOptionsStore.getState().setOutputFolder(folder);
              }
            } catch {
              set({ isCompressing: false });
              return;
            }

            invokeBackend('compress', {
              options: {
                compression_options: useCompressionOptionsStore.getState().getCompressionOptions(),
                resize_options: useResizeOptionsStore.getState().getResizeOptions(),
                output_options: useOutputOptionsStore.getState().getOutputOptions(),
              },
              threads: useSettingsStore.getState().threadsCount,
              baseFolder: get().baseFolder,
            })
              .catch((e) => {
                console.error(e);
                //void error(e.message);
                // for (const id of ids) {
                //   useFileListStore.getState().updateFile(id, { status: IMAGE_STATUS.ERROR, info: e.toString() }); //TODO maybe we don't need to set all of them as errors
                // }
              })
              .finally(useFileListStore.getState().finishCompression);
          },
          updateFile: (id: string, updatedData: Partial<CImage>) =>
            set((state) => {
              const index = state.fileList.findIndex((file) => file.id === id);
              if (index !== -1) {
                state.fileList[index] = { ...state.fileList[index], ...updatedData };
              }
            }),
          invokePauseCompression: async () => {
            set({ isCompressionCancelling: true });
            try {
              await invokeBackend('pause_compression');
            } catch (e) {
              console.error('Failed to pause compression', e);
              set({ isCompressionCancelling: false });
            }
          },
          invokeCancelCompression: async () => {
            set({ isCompressionCancelling: true, isCompressionPaused: false });
            try {
              await invokeBackend('cancel_compression');
            } catch (e) {
              console.error('Failed to cancel compression', e);
              set({ isCompressionCancelling: false });
            }
          },
          invokeResumeCompression: async () => {
            await invokeBackend('resume_compression');
            set({ isCompressionPaused: false, isCompressionCancelling: false });
          },
          finishCompression: async () => {
            set({
              isCompressing: false,
              compressionProgress: { current: 0, total: 0 },
              isCompressionPaused: false,
              isCompressionCancelling: false,
            });
            useUIStore.getState().setCompressionProgressDialogMinimized(false);
            await execPostCompressionAction(useSettingsStore.getState().postCompressionAction);
          },
          removeItems: async (ids: string[]) => {
            return invokeBackend<FileListPayload>('remove_items_from_list', { keys: ids })
              .then((payload) => {
                get().updateList(payload);
                get().setSelectedItems(get().selectedItems.filter((el) => !ids.includes(el)));
              })
              .catch(() => {}); //TODO Log
          },
          clearList: async () => {
            return invokeBackend<FileListPayload>('clear_list')
              .then((payload: FileListPayload) => {
                get().updateList(payload);
                set({ selectedItems: [] });
              })
              .catch(() => {}); //TODO Log
          },
        }),
        {
          name: 'file-list-store',
          storage: createJSONStorage(() => sessionStorage),
          partialize: (state) =>
            Object.fromEntries(Object.entries(state).filter(([key]) => !['fileList'].includes(key))),
        },
      ),
    ),
  ),
);

// Subscribe to changes in currentPage to fetch new images
useFileListStore.subscribe(
  (state) => state.currentPage,
  async (currentPage: number) => {
    useFileListStore.getState().setIsListLoading(true);
    invokeBackend<FileListPayload>('change_page', { page: currentPage })
      .then((payload) => useFileListStore.getState().updateList(payload))
      .finally(() => useFileListStore.getState().setIsListLoading(false));
  },
);

export default useFileListStore;

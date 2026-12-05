import FileListTable from '@/components/file-list/FileListTable.tsx';
import FileListPagination from '@/components/file-list/FileListPagination.tsx';
import { Search, Trash2, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import useFileListStore from '@/stores/file-list.store.ts';
import usePreviewStore from '@/stores/preview.store';
import { Button } from '../ui/button';
import { useListLoading } from '@/hooks/useListLoading';

function ListPanel() {
  const { t } = useTranslation();
  const { invokePreview } = usePreviewStore();
  const { selectedItems, isCompressing, totalFiles, removeItems, clearList } = useFileListStore();
  const { start: startLoading, stop: stopLoading } = useListLoading();

  return (
    <div className="size-full rounded-2xl">
      <div className="flex size-full flex-col rounded-2xl">
        <FileListTable></FileListTable>
        <div className="bg-card flex min-h-[40px] items-center justify-between rounded-b-2xl p-1.5">
          <div className="flex flex-1 justify-start gap-2">
            <Button
              disabled={selectedItems.length === 0 || isCompressing}
              size="xs"
              title={t('actions.remove')}
              variant="destructive"
              onClick={() => {
                startLoading();
                removeItems(selectedItems).finally(stopLoading);
              }}
            >
              <X></X>
              <span>{t('actions.remove')}</span>
              {selectedItems.length > 0 && <span>&nbsp;({selectedItems.length})</span>}
            </Button>
            <Button
              disabled={totalFiles === 0 || isCompressing}
              size="xs"
              title={t('actions.clear')}
              variant="destructive"
              onClick={() => {
                startLoading();
                clearList().finally(stopLoading);
              }}
            >
              <Trash2></Trash2>
              <span>{t('actions.clear')}</span>
            </Button>
          </div>
          <div className="flex flex-1 justify-center">
            <FileListPagination></FileListPagination>
          </div>
          <div className="flex flex-1 justify-end">
            <Button
              disabled={selectedItems.length === 0 || isCompressing}
              size="xs"
              variant="ghost"
              onClick={() => invokePreview(selectedItems)}
            >
              <Search></Search>
              <span>{t('actions.preview')}</span>
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}

export default ListPanel;

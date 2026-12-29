import { Trans, useLingui } from '@lingui/react/macro';
import * as stylex from '@stylexjs/stylex';
import { useSuspenseQuery } from '@tanstack/react-query';
import { createFileRoute } from '@tanstack/react-router';
import { ask, open } from '@tauri-apps/plugin-dialog';
import { useCallback } from 'react';

import LibraryAPI from '../api/LibraryAPI';
import SettingsAPI from '../api/SettingsAPI';
import * as Setting from '../components/Setting';
import CheckboxSetting from '../components/SettingCheckbox';
import Button from '../elements/Button';
import Flexbox from '../elements/Flexbox';
import useInvalidate, { useInvalidateCallback } from '../hooks/useInvalidate';
import ConfigBridge from '../lib/bridge-config';
import { configQuery, scanStatusQuery } from '../lib/queries';
import { SCAN_CHANGE_LABELS } from '../lib/scan-versions';
import useLibraryStore from '../lib/store';

export const Route = createFileRoute('/settings/library')({
  component: ViewSettingsLibrary,
});

function ViewSettingsLibrary() {
  const config = useSuspenseQuery(configQuery).data;
  const scanStatus = useSuspenseQuery(scanStatusQuery).data;
  const libraryFolders = config.library_folders;
  const { i18n, t } = useLingui();
  const reasons = scanStatus.pending_changes
    .map((change) => i18n._(SCAN_CHANGE_LABELS[change]))
    .join(', ');

  const isLibraryRefreshing = useLibraryStore((state) => state.refreshing);
  const invalidate = useInvalidate();

  const isStartupReminderDismissed =
    config.dismissed_scan_version >= scanStatus.current_version;

  const toggleScanReminder = useInvalidateCallback(async () => {
    await ConfigBridge.set(
      'dismissed_scan_version',
      isStartupReminderDismissed ? 0 : scanStatus.current_version,
    );
  });

  const addLibraryFolders = useCallback(async () => {
    const paths = await open({
      directory: true,
      multiple: true,
    });

    if (paths == null) {
      return;
    }

    await LibraryAPI.addLibraryFolders(paths);
    await invalidate();
  }, [invalidate]);

  return (
    <>
      <Setting.Section>
        <Setting.Title>
          <Trans>Files</Trans>
        </Setting.Title>
        {libraryFolders.length === 0 && (
          <Setting.Description>
            <Trans>There are no folders in your library.</Trans>
          </Setting.Description>
        )}
        {libraryFolders.length > 0 && (
          <ul {...stylex.props(styles.libraryFolders)}>
            {config.library_folders.map((folder) => {
              return (
                <li key={folder}>
                  <Flexbox align="center">
                    <button
                      type="button"
                      {...stylex.props(styles.libraryFoldersRemove)}
                      title={t`Remove`}
                      data-museeks-action
                      onClick={() =>
                        LibraryAPI.removeLibraryFolder(folder).then(invalidate)
                      }
                    >
                      &times;
                    </button>
                    <span>{folder}</span>
                  </Flexbox>
                </li>
              );
            })}
          </ul>
        )}
        <Flexbox gap={4}>
          <Button
            disabled={isLibraryRefreshing}
            onClick={useInvalidateCallback(addLibraryFolders)}
          >
            <Trans>Add folder</Trans>
          </Button>
          <Button
            disabled={isLibraryRefreshing || libraryFolders.length === 0}
            onClick={useInvalidateCallback(() => LibraryAPI.scan())}
          >
            <Trans>Scan</Trans>
          </Button>
          <Button
            disabled={isLibraryRefreshing || libraryFolders.length === 0}
            onClick={useInvalidateCallback(async () => {
              await LibraryAPI.confirmAndRefresh();
            })}
            title={t`Force the refresh of all tracks tags`}
          >
            <Trans>Refresh</Trans>
          </Button>
        </Flexbox>
        <Setting.Description>
          <Trans>
            <code>.m3u</code> files will also be imported as playlists.
          </Trans>
        </Setting.Description>
        {scanStatus.pending_changes.length > 0 && (
          <Setting.Description>
            <span {...stylex.props(styles.scanNotice)}>
              <Trans>
                Library refresh recommended to pick up newer metadata ({reasons}
                ).
              </Trans>{' '}
              <button
                type="button"
                {...stylex.props(styles.scanNoticeDismiss)}
                onClick={toggleScanReminder}
              >
                {isStartupReminderDismissed ? (
                  <Trans>Remind me on startup</Trans>
                ) : (
                  <Trans>Don't remind me on startup</Trans>
                )}
              </button>
            </span>
          </Setting.Description>
        )}
      </Setting.Section>
      <Setting.Section>
        <CheckboxSetting
          title={t`Automatically refresh library on startup`}
          value={config.library_autorefresh}
          onChange={useInvalidateCallback(SettingsAPI.toggleLibraryAutorefresh)}
        />
      </Setting.Section>
      <Setting.Section>
        <Setting.Title>
          <Trans>Danger zone</Trans>
        </Setting.Title>
        <Setting.Description>
          <Trans>Delete all tracks and playlists from Museeks.</Trans>
        </Setting.Description>
        <Flexbox>
          <Button
            relevancy="danger"
            title={t`Fully reset the library`}
            disabled={isLibraryRefreshing}
            onClick={useInvalidateCallback(async () => {
              const confirm = await ask(
                t`All your tracks and playlists will be deleted from Museeks.`,
                {
                  title: t`Reset library?`,
                  kind: 'warning',
                  cancelLabel: t`Cancel`,
                  okLabel: t`Reset`,
                },
              );

              if (confirm) {
                await LibraryAPI.reset();
              }
            })}
          >
            <Trans>Reset library</Trans>
          </Button>
        </Flexbox>
      </Setting.Section>
    </>
  );
}

const styles = stylex.create({
  libraryFolders: {
    listStyle: 'none',
    paddingBlock: '4px',
    paddingInline: '8px',
    margin: '0',
    fontFamily: 'monospace',
    borderStyle: 'solid',
    borderWidth: '1px',
    borderColor: 'var(--border-color)',
    overflowX: 'auto',
    whiteSpace: 'pre',
    width: '120%',
  },
  scanNotice: {
    display: 'inline-block',
    borderLeftStyle: 'solid',
    borderLeftWidth: '2px',
    borderLeftColor: 'var(--main-color)',
    paddingLeft: '8px',
    color: 'var(--text)',
  },
  scanNoticeDismiss: {
    borderStyle: 'none',
    backgroundColor: 'transparent',
    padding: 0,
    font: 'inherit',
    color: 'var(--text-muted)',
    textDecoration: 'underline',
    cursor: 'pointer',
  },
  libraryFoldersRemove: {
    color: 'red',
    borderStyle: 'none',
    backgroundColor: 'transparent',
    appearance: 'none',
    fontSize: '16px',
  },
});

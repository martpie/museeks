import { useLingui } from '@lingui/react/macro';
import * as stylex from '@stylexjs/stylex';
import { createRootRoute, Outlet, useLocation } from '@tanstack/react-router';
import { ask } from '@tauri-apps/plugin-dialog';
import { info } from '@tauri-apps/plugin-log';
import { useEffect, useRef } from 'react';

import LibraryAPI from '../api/LibraryAPI';
import SettingsAPI from '../api/SettingsAPI';
import AppEvents from '../components/AppEvents';
import DropzoneImport from '../components/DropzoneImport';
import { ErrorView, NotFoundView } from '../components/GlobalErrors';
import GlobalKeyBindings from '../components/GlobalKeyBindings';
import Header from '../components/Header';
import IPCNavigationEvents from '../components/IPCNavigationEvents';
import IPCPlayerEvents from '../components/IPCPlayerEvents';
import LibraryEvents from '../components/LibraryEvents';
import Navigation from '../components/Navigation';
import PlayerEvents from '../components/PlayerEvents';
import Toasts from '../components/Toasts';
import useInvalidate from '../hooks/useInvalidate';
import ConfigBridge from '../lib/bridge-config';
import { configQuery, scanStatusQuery } from '../lib/queries';
import queryClient from '../lib/query-client';
import { SCAN_CHANGE_LABELS } from '../lib/scan-versions';
import { logAndNotifyError } from '../lib/utils';

type Search = {
  jump_to_playing_track?: boolean;
};

export const Route = createRootRoute({
  component: ViewRoot,
  errorComponent: ErrorView,
  notFoundComponent: NotFoundView,
  loader: () => queryClient.ensureQueryData(configQuery),
  validateSearch: (search): Search => {
    // Why circumvolutions here? If the key is defined, it will be added to the
    // fragment of the URL (after the #), which will prevent the default_view
    // plugin to navigate to the default view.
    const jump_to_playing_track = Boolean(search?.jump_to_playing_track);

    if (jump_to_playing_track === true) {
      return {
        jump_to_playing_track,
      };
    }

    return {};
  },
});

function ViewRoot() {
  const invalidate = useInvalidate();
  const { i18n, t } = useLingui();
  const hasCheckedScanVersion = useRef(false);

  useEffect(() => {
    // If the app imported tracks, we need to refresh route data, but it seems invalidate is not super stable
    SettingsAPI.init(invalidate).catch(logAndNotifyError);
  }, [invalidate]);

  useEffect(() => {
    if (hasCheckedScanVersion.current) {
      return;
    }
    hasCheckedScanVersion.current = true;

    async function checkScanStatus() {
      const [scanStatus, dismissedScanVersion, libraryFolders] =
        await Promise.all([
          queryClient.ensureQueryData(scanStatusQuery),
          ConfigBridge.get('dismissed_scan_version'),
          ConfigBridge.get('library_folders'),
        ]);

      if (
        libraryFolders.length > 0 &&
        scanStatus.pending_changes.length > 0 &&
        dismissedScanVersion < scanStatus.current_version
      ) {
        const reasons = scanStatus.pending_changes
          .map((change) => i18n._(SCAN_CHANGE_LABELS[change]))
          .join(', ');

        const shouldRefresh = await ask(
          `${t`Library refresh recommended to pick up newer metadata (${reasons}).`} ${t`You can always refresh later from Settings.`}`,
          {
            title: t`Library update available`,
            kind: 'info',
            okLabel: t`Refresh`,
            cancelLabel: t`Later`,
          },
        );

        if (shouldRefresh) {
          const refreshed = await LibraryAPI.confirmAndRefresh();
          if (refreshed) {
            await invalidate();
          }
        }
      }
    }

    checkScanStatus().catch(logAndNotifyError);
  }, [i18n, invalidate, t]);

  // Log each navigation to the console for debug purposes
  const location = useLocation();

  useEffect(() => {
    info(`Navigated to: ${location.pathname}`);
  }, [location]);

  return (
    <div
      {...stylex.props(styles.root)}
      data-museeks-os={window.__MUSEEKS_PLATFORM}
    >
      {/** Bunch of global event handlers */}
      <IPCNavigationEvents />
      <IPCPlayerEvents />
      <AppEvents />
      <LibraryEvents />
      <PlayerEvents />
      <GlobalKeyBindings />

      {/** The actual app */}
      <Header />
      <Navigation />
      <main
        aria-label={t`Application main content`}
        {...stylex.props(styles.mainContent)}
      >
        <Outlet />
      </main>

      {/** Out-of-the-flow UI bits */}
      <Toasts />
      <DropzoneImport />
    </div>
  );
}

const styles = stylex.create({
  root: {
    display: 'flex',
    flexDirection: 'column',
    height: '100%',
  },
  mainContent: {
    order: 1,
    width: '100%',
    flexGrow: 1,
    flexShrink: 1,
    flexBasis: 'auto',
    position: 'relative',
    display: 'flex',
    flexDirection: 'column',
    minHeight: 0,
  },
});

import { getCurrentWindow, type Theme } from '@tauri-apps/api/window';
import { useEffect } from 'react';

import SettingsAPI from '../api/SettingsAPI';
import { logAndNotifyError } from '../lib/utils';
import { isDev, preventNativeDefault } from '../lib/utils-events';

function onSystemThemeChange({ payload }: { payload: Theme }) {
  SettingsAPI.handleSystemThemeChange(payload).catch(logAndNotifyError);
}

/**
 * Handle app-level IPC Events init and cleanup
 */
function AppEvents() {
  useEffect(() => {
    // Prevent drop events on the window
    window.addEventListener('dragover', preventNativeDefault, false);
    window.addEventListener('drop', preventNativeDefault, false);

    // Disable the default context menu on production builds
    if (!isDev()) {
      window.addEventListener('contextmenu', preventNativeDefault);
    }

    const unlistenSystemThemeChange =
      getCurrentWindow().onThemeChanged(onSystemThemeChange);

    return function cleanup() {
      window.removeEventListener('dragover', preventNativeDefault, false);
      window.removeEventListener('drop', preventNativeDefault, false);

      if (!isDev()) {
        window.removeEventListener('contextmenu', preventNativeDefault);
      }

      void unlistenSystemThemeChange.then((unlisten) => unlisten());
    };
  }, []);

  return null;
}

export default AppEvents;

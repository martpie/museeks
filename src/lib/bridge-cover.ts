import { convertFileSrc, invoke } from '@tauri-apps/api/core';

import type { CoverResolution } from '../generated/typings';

export type { CoverResolution };

/**
 * Bridge for retrieving cover art URLs (`cover://`) and cached file paths.
 * Grouped here so it's easy to mock in E2E tests.
 */
const CoverBridge = {
  /**
   * Build a custom-protocol URL (`cover://localhost/<trackID>` on macOS/Linux,
   * `http://cover.localhost/<trackID>` on Windows) for rendering a track's cover
   * directly in an `<img>` element without JSON/base64 IPC overhead.
   */
  getUrl(
    trackID: string,
    resolution: CoverResolution = 'default',
    version = 0,
  ): string | null {
    if (!trackID) {
      return null;
    }

    const baseUrl = convertFileSrc(trackID, 'cover');
    const params = new URLSearchParams();

    if (resolution !== 'default') {
      params.set('resolution', resolution);
    }

    if (version > 0) {
      params.set('v', String(version));
    }

    const query = params.toString();
    return query ? `${baseUrl}?${query}` : baseUrl;
  },

  /**
   * Resolve a track's cover art by track ID into the on-disk thumbnail cache and
   * return the local filesystem path (used by OS notifications, MediaSession, and
   * native media controls).
   */
  async getPath(
    trackID: string,
    resolution?: CoverResolution,
  ): Promise<string | null> {
    if (!trackID) {
      return null;
    }

    return invoke<string | null>('plugin:cover|get_cover_path', {
      id: trackID,
      ...(resolution && resolution !== 'default' ? { resolution } : {}),
    });
  },
};

export default CoverBridge;

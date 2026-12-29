import { convertFileSrc, invoke } from '@tauri-apps/api/core';

import type { CoverResolution } from '../generated/typings';

export type { CoverResolution };

/**
 * Build a custom-protocol URL (`cover://localhost/<trackId>` on macOS/Linux,
 * `http://cover.localhost/<trackId>` on Windows) for rendering a track's cover
 * directly in an `<img>` element without JSON/base64 IPC overhead.
 */
export function getCoverUrl(
  trackId: string,
  resolution: CoverResolution = 'default',
  version = 0,
): string | null {
  if (!trackId) {
    return null;
  }

  const baseUrl = convertFileSrc(trackId, 'cover');
  const params = new URLSearchParams();

  if (resolution !== 'default') {
    params.set('resolution', resolution);
  }

  if (version > 0) {
    params.set('v', String(version));
  }

  const query = params.toString();
  return query ? `${baseUrl}?${query}` : baseUrl;
}

/**
 * Resolve a track's cover art by track ID into the on-disk thumbnail cache and
 * return the local filesystem path (used by OS notifications, MediaSession, and
 * native media controls).
 */
export async function getCoverPath(
  trackId: string,
  resolution?: CoverResolution,
): Promise<string | null> {
  if (!trackId) {
    return null;
  }

  return invoke<string | null>('plugin:cover|get_cover_path', {
    id: trackId,
    ...(resolution && resolution !== 'default' ? { resolution } : {}),
  });
}

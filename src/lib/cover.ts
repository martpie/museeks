import { convertFileSrc, invoke } from '@tauri-apps/api/core';

import type { CoverSize } from '../generated/typings';

export type { CoverSize };

/**
 * Build a custom-protocol URL (`cover://localhost/...` on macOS/Linux,
 * `http://cover.localhost/...` on Windows) for rendering a track's cover
 * directly in an `<img>` element without JSON/base64 IPC overhead.
 */
export function getCoverUrl(
  path: string,
  size: CoverSize = 'md',
  version = 0,
): string | null {
  if (!path) {
    return null;
  }

  const baseUrl = convertFileSrc(path, 'cover');
  const params = new URLSearchParams({ size });

  if (version > 0) {
    params.set('v', String(version));
  }

  return `${baseUrl}?${params.toString()}`;
}

/**
 * Resolve a track's cover art into the on-disk thumbnail cache and return
 * the local filesystem path (used by OS notifications, MediaSession, and
 * native media controls).
 */
export async function getCoverPath(
  path: string,
  size: CoverSize = 'md',
): Promise<string | null> {
  if (!path) {
    return null;
  }

  return invoke<string | null>('plugin:cover|get_cover_path', {
    path,
    size,
  });
}

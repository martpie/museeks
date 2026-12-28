import type { MessageDescriptor } from '@lingui/core';
import { msg } from '@lingui/core/macro';

import type { ScanChange } from '../generated/typings';

/**
 * Exhaustive mapping from Rust `ScanChange` variants (`src-tauri/src/libs/migrations.rs`)
 * to user-facing translated labels. TypeScript enforces that every new variant has a label.
 */
export const SCAN_CHANGE_LABELS: Record<ScanChange, MessageDescriptor> = {
  '04_add_album_artist_sort_column': msg`better artist sorting`,
};

import { invoke } from '@tauri-apps/api/core';
import { info } from '@tauri-apps/plugin-log';

import type {
  Artist,
  Playlist,
  ScanResult,
  ScanStatus,
  Track,
  TrackGroup,
} from '../generated/typings';

export interface DatabaseBridgeInterface {
  getAllTracks(): Promise<Array<Track>>;
  getTracks(trackIDs: Array<string>): Promise<Array<Track>>;
  updateTrack(track: Track): Promise<Track>;
  removeTracks(trackIDs: Array<string>): Promise<Array<Track>>;
  importTracks(
    importPaths: Array<string>,
    refresh?: boolean,
  ): Promise<ScanResult>;
  getAllArtists(): Promise<Array<Artist>>;
  getArtistTracks(artist: string): Promise<Array<TrackGroup>>;
  hasCompilations(): Promise<boolean>;
  getCompilationAlbums(): Promise<Array<TrackGroup>>;
  getAllPlaylists(): Promise<Array<Playlist>>;
  getPlaylist(id: string): Promise<Playlist>;
  createPlaylist(name: string, ids: Array<string>): Promise<Playlist>;
  renamePlaylist(id: string, name: string): Promise<Playlist>;
  setPlaylistTracks(id: string, tracks: Array<string>): Promise<Playlist>;
  exportPlaylist(id: string): Promise<void>;
  deletePlaylist(id: string): Promise<void>;
  reset(): Promise<string | null>;
  getScanStatus(): Promise<ScanStatus>;
}

/**
 * Bridge for the UI to communicate with the backend and manipulate the Database.
 * Grouped here so they're easier to mock in E2E tests.
 */
class DatabaseBridge implements DatabaseBridgeInterface {
  // ---------------------------------------------------------------------------
  // Library read/write actions
  // ---------------------------------------------------------------------------

  async getAllTracks(): Promise<Array<Track>> {
    return invoke<Array<Track>>('plugin:database|get_all_tracks');
  }

  async getTracks(trackIDs: Array<string>): Promise<Array<Track>> {
    return invoke('plugin:database|get_tracks', {
      ids: trackIDs,
    });
  }

  async updateTrack(track: Track): Promise<Track> {
    return invoke('plugin:database|update_track', {
      track,
    });
  }

  async removeTracks(trackIDs: Array<string>): Promise<Array<Track>> {
    return invoke('plugin:database|remove_tracks', {
      ids: trackIDs,
    });
  }

  async importTracks(
    importPaths: Array<string>,
    refresh = false,
  ): Promise<ScanResult> {
    return invoke('plugin:database|scan_library', {
      importPaths,
      refresh,
    });
  }

  async getAllArtists(): Promise<Array<Artist>> {
    return invoke<Array<Artist>>('plugin:database|get_artists');
  }

  async getArtistTracks(artist: string): Promise<Array<TrackGroup>> {
    return invoke('plugin:database|get_artist_tracks', { artist });
  }

  async hasCompilations(): Promise<boolean> {
    return invoke('plugin:database|has_compilations');
  }

  async getCompilationAlbums(): Promise<Array<TrackGroup>> {
    return invoke('plugin:database|get_compilation_albums');
  }

  // ---------------------------------------------------------------------------
  // Playlists read/write actions
  // ---------------------------------------------------------------------------

  async getAllPlaylists(): Promise<Array<Playlist>> {
    return invoke('plugin:database|get_all_playlists');
  }

  async getPlaylist(id: string): Promise<Playlist> {
    return invoke('plugin:database|get_playlist', {
      id,
    });
  }

  async createPlaylist(name: string, ids: Array<string>): Promise<Playlist> {
    return invoke('plugin:database|create_playlist', {
      name,
      ids,
    });
  }

  async renamePlaylist(id: string, name: string): Promise<Playlist> {
    return invoke('plugin:database|rename_playlist', {
      id,
      name,
    });
  }

  async setPlaylistTracks(
    id: string,
    tracks: Array<string>,
  ): Promise<Playlist> {
    return invoke('plugin:database|set_playlist_tracks', {
      id,
      tracks,
    });
  }

  async exportPlaylist(id: string): Promise<void> {
    return invoke('plugin:database|export_playlist', {
      id,
    });
  }

  async deletePlaylist(id: string): Promise<void> {
    return invoke('plugin:database|delete_playlist', {
      id,
    });
  }

  // ---------------------------------------------------------------------------
  // Common
  // ---------------------------------------------------------------------------
  async reset(): Promise<string | null> {
    return invoke('plugin:database|reset');
  }

  async getScanStatus(): Promise<ScanStatus> {
    return invoke<ScanStatus>('plugin:database|get_scan_status');
  }
}

export default withExecutionTimeLogging(new DatabaseBridge());

/**
 * Helper to log the time it takes to execute any DatabaseBridge method.
 */
function withExecutionTimeLogging<T extends object>(target: T): T {
  return new Proxy(target, {
    get(obj, prop, receiver) {
      const value = Reflect.get(obj, prop, receiver);

      if (typeof value !== 'function') {
        return value;
      }

      return async function loggedMethod(...args: unknown[]) {
        const startTime = Date.now();
        const result = await value.apply(obj, args);
        info(`[DatabaseBridge] ${String(prop)} (${Date.now() - startTime}ms)`);
        return result;
      };
    },
  });
}

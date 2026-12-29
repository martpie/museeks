import type {
  Artist,
  Playlist,
  ScanResult,
  ScanStatus,
  Track,
  TrackGroup,
} from '../../generated/typings';
import type { DatabaseBridgeInterface } from '../bridge-database';
import { stripAccents } from '../utils-library';

function mockGroupingLabel(value: string): string {
  const firstChar = stripAccents(value).toUpperCase().trim()[0] ?? '';
  return firstChar >= 'A' && firstChar <= 'Z' ? firstChar : '#';
}

// Thank you Pixabay for the copyright-free tracks
const MOCK_TRACKS: Array<Track> = [
  {
    id: '0',
    title: 'Whiskey Blues',
    artists: ['Captain_Sleepy'],
    album: 'Another Album',
    duration: 300,
    album_artist: 'Captain_Sleepy',
    album_artist_sort: 'Captain_Sleepy',
    year: 2025,
    disk_no: 1,
    disk_of: 1,
    track_no: 1,
    track_of: 1,
    genres: ['rock', 'blues'],
    path: '/whiskey-blues.mp3',
    is_compilation: false,
  },
  {
    id: '1',
    title: 'Majestic Blues',
    artists: ['Desicomix07'],
    album: 'Pixabay',
    duration: 300,
    album_artist: 'Desicomix07',
    album_artist_sort: 'Desicomix07',
    year: 2025,
    disk_no: 1,
    disk_of: 1,
    track_no: 1,
    track_of: 2,
    genres: ['blues'],
    path: '/majestic-blues.mp3',
    is_compilation: false,
  },
  {
    id: '2',
    title: 'Romantic Blues',
    artists: ['Jean-Paul-V'],
    album: 'Pixabay',
    duration: 300,
    album_artist: 'Jean-Paul-V',
    album_artist_sort: 'Jean-Paul-V',
    year: 2025,
    disk_no: 1,
    disk_of: 1,
    track_no: 2,
    track_of: 2,
    genres: ['blues'],
    path: '/romantic-blues.mp3',
    is_compilation: false,
  },
];

const MOCK_ARTIST_GROUPS: Record<string, Array<TrackGroup>> = {
  Captain_Sleepy: [
    {
      label: 'Another Album',
      year: 2025,
      genres: ['rock', 'blues'],
      duration: 300,
      tracks: [MOCK_TRACKS[0]],
    },
  ],
  Desicomix07: [
    {
      label: 'Pixabay',
      year: 2025,
      genres: ['blues'],
      duration: 300,
      tracks: [MOCK_TRACKS[1]],
    },
  ],
  'Jean-Paul-V': [
    {
      label: 'Pixabay',
      year: 2025,
      genres: ['blues'],
      duration: 300,
      tracks: [MOCK_TRACKS[2]],
    },
  ],
};

// Weirdly, when using a class property, accessing it is extremely slow. No idea why. May be a webkit issue.
let tracks: Array<Track> = [];
let playlists: Array<Playlist> = [];
let nextPlaylistId = 0;
let scanStatus: ScanStatus = {
  version: 1,
  current_version: 1,
  pending_changes: [],
};

class DatabaseBridge implements DatabaseBridgeInterface {
  async getAllTracks(): Promise<Array<Track>> {
    return tracks;
  }

  async getTracks(trackIDs: Array<string>): Promise<Array<Track>> {
    return trackIDs
      .map((id) => tracks.find((track) => track.id === id))
      .filter((track): track is Track => track != null);
  }

  async updateTrack(track: Track): Promise<Track> {
    tracks = tracks.map((t) => (t.id === track.id ? { ...track } : t));
    return { ...track };
  }

  async removeTracks(trackIDs: Array<string>): Promise<Array<Track>> {
    const removedSet = new Set(trackIDs);
    const removed = tracks.filter((track) => removedSet.has(track.id));
    tracks = tracks.filter((track) => !removedSet.has(track.id));
    playlists = playlists.map((playlist) => ({
      ...playlist,
      tracks: playlist.tracks.filter((id) => !removedSet.has(id)),
    }));
    return removed;
  }

  async importTracks(
    _importPaths: Array<string>,
    refresh = false,
  ): Promise<ScanResult> {
    tracks = MOCK_TRACKS;

    if (refresh) {
      scanStatus = {
        version: scanStatus.current_version,
        current_version: scanStatus.current_version,
        pending_changes: [],
      };
    }

    return {
      playlist_count: 0,
      track_count: 0,
      playlist_failures: 0,
      track_failures: 0,
    };
  }

  async getAllArtists(): Promise<Array<Artist>> {
    return tracks.length > 0
      ? Object.keys(MOCK_ARTIST_GROUPS).map((artist) => ({
          label: artist,
          sort_as: artist,
          grouping_label: mockGroupingLabel(artist),
        }))
      : [];
  }

  async getArtistTracks(artist: string): Promise<Array<TrackGroup>> {
    return tracks.length > 0 ? (MOCK_ARTIST_GROUPS[artist] ?? []) : [];
  }

  async hasCompilations(): Promise<boolean> {
    return false;
  }

  async getCompilationAlbums(): Promise<Array<TrackGroup>> {
    return [];
  }

  async getAllPlaylists(): Promise<Array<Playlist>> {
    return playlists.map((playlist) => ({
      ...playlist,
      tracks: [...playlist.tracks],
    }));
  }

  async getPlaylist(id: string): Promise<Playlist> {
    const playlist = playlists.find((p) => p.id === id);
    if (!playlist) throw 'Playlist not found';
    return { ...playlist, tracks: [...playlist.tracks] };
  }

  async createPlaylist(name: string, ids: Array<string>): Promise<Playlist> {
    const playlist: Playlist = {
      id: String(nextPlaylistId++),
      name,
      grouping_label: mockGroupingLabel(name),
      tracks: [...new Set(ids)],
      import_path: null,
    };
    playlists = [...playlists, playlist];
    return { ...playlist, tracks: [...playlist.tracks] };
  }

  async renamePlaylist(id: string, name: string): Promise<Playlist> {
    await this.getPlaylist(id);
    playlists = playlists.map((p) =>
      p.id === id ? { ...p, name, grouping_label: mockGroupingLabel(name) } : p,
    );
    return this.getPlaylist(id);
  }

  async setPlaylistTracks(
    id: string,
    trackIDs: Array<string>,
  ): Promise<Playlist> {
    await this.getPlaylist(id);
    const uniqueTrackIDs = [...new Set(trackIDs)];
    playlists = playlists.map((p) =>
      p.id === id ? { ...p, tracks: uniqueTrackIDs } : p,
    );
    return this.getPlaylist(id);
  }

  async exportPlaylist(_id: string): Promise<void> {
    return;
  }

  async deletePlaylist(id: string): Promise<void> {
    playlists = playlists.filter((p) => p.id !== id);
  }

  async reset(): Promise<string | null> {
    tracks = [];
    playlists = [];
    nextPlaylistId = 0;
    scanStatus = {
      version: 1,
      current_version: 1,
      pending_changes: [],
    };
    return null;
  }

  async getScanStatus(): Promise<ScanStatus> {
    return scanStatus;
  }
}

export default new DatabaseBridge();

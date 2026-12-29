import { describe, expect, test } from 'vite-plus/test';

import type { Track } from '../../generated/typings';
import { shuffleTracks } from '../utils-player';

function makeTrack(id: string): Track {
  return {
    id,
    path: `/music/${id}.mp3`,
    title: `Track ${id}`,
    album: 'Album',
    album_artist: 'Artist',
    album_artist_sort: 'Artist',
    artists: ['Artist'],
    genres: [],
    year: null,
    duration: 180,
    track_no: 1,
    track_of: 1,
    disk_no: 1,
    disk_of: 1,
    is_compilation: false,
  };
}

describe('shuffleTracks', () => {
  test('keeps the active track at index 0 and preserves all remaining tracks without mutating input', () => {
    const tracks = [
      makeTrack('a'),
      makeTrack('b'),
      makeTrack('c'),
      makeTrack('d'),
      makeTrack('e'),
    ];
    const originalIds = tracks.map((t) => t.id);

    const shuffled = shuffleTracks(tracks, 2);

    expect(tracks.map((t) => t.id)).toStrictEqual(originalIds);
    expect(shuffled[0].id).toBe('c');
    expect(shuffled.map((t) => t.id).sort()).toStrictEqual([
      'a',
      'b',
      'c',
      'd',
      'e',
    ]);
  });

  test('preserves duplicate tracks and handles single-track queues', () => {
    const duplicateQueue = [
      makeTrack('a'),
      makeTrack('b'),
      makeTrack('a'),
      makeTrack('c'),
    ];
    const shuffled = shuffleTracks(duplicateQueue, 1);

    expect(shuffled[0].id).toBe('b');
    expect(shuffled.map((t) => t.id).sort()).toStrictEqual([
      'a',
      'a',
      'b',
      'c',
    ]);

    const single = [makeTrack('only')];
    expect(shuffleTracks(single, 0).map((t) => t.id)).toStrictEqual(['only']);
  });
});

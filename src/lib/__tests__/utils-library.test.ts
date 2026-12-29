import { describe, expect, test } from 'vite-plus/test';

import type { Track } from '../../generated/typings';
import {
  getSortOrder,
  removeRedundantFolders,
  sortTracks,
  stripAccents,
} from '../utils-library';

describe('stripAccents', () => {
  test('should remove all accentutated characters in a string by its non-accentuated version', () => {
    expect(
      stripAccents(
        'AbCdÀÁÂÃÄÅĄĀàáâãäåąāÒÓÔÕÕÖØòóôõöøÈÉÊËĘĒèéêëðęēÇĆČçćčÐÌÍÎÏĪìíîïīÙÚÛÜŪùúûüūÑŅñņŠŚšśŸÿýŽŹŻžźżŁĻłļŃŅńņàáãảạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệđùúủũụưừứửữựòóỏõọôồốổỗộơờớởỡợìíỉĩịäëïîüûñçýỳỹỵỷğışĞİŞĢģĶķ',
      ),
    ).toStrictEqual(
      'abcdaaaaaaaaaaaaaaaaoooooooooooooeeeeeeeeeedeeccccccdiiiiiiiiiiuuuuuuuuuunnnnssssyyyzzzzzzllllnnnnaaaaaaaaaaaaaaaaaeeeeeeeeeeeduuuuuuuuuuuoooooooooooooooooiiiiiaeiiuuncyyyyygisgisggkk',
    );
  });

  test('matches Rust fold_ascii for eth, sharp s, and uppercase Vietnamese diacritics', () => {
    expect(stripAccents('ðÐĐ')).toBe('ddd');
    expect(stripAccents('Straße')).toBe('strasse');
    expect(stripAccents('ĂĐƠƯÝ')).toBe('adouy');
  });
});

describe('removeRedundantFolders', () => {
  test('should return the same array if there are no duplicates or subpaths', () => {
    expect(
      removeRedundantFolders(['/users/me/music', '/users/me/videos']),
    ).toStrictEqual(['/users/me/music', '/users/me/videos']);
  });

  test('should remove duplicate entries', () => {
    expect(
      removeRedundantFolders([
        '/users/me/music',
        '/users/me/videos',
        '/users/me/music',
      ]),
    ).toStrictEqual(['/users/me/music', '/users/me/videos']);
  });

  test('should remove subpaths', () => {
    expect(
      removeRedundantFolders([
        '/tmp/data/music',
        '/users/me/music',
        '/users/me/music/archive',
        '/tmp/data',
      ]),
    ).toStrictEqual(['/users/me/music', '/tmp/data']);
  });
});

function makeTrack(overrides: Partial<Track>): Track {
  return {
    id: '1',
    path: '/music/track.mp3',
    title: 'Track',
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
    ...overrides,
  };
}

describe('sortTracks by Artist', () => {
  test('sorts using album_artist_sort (ignoring accents and case)', () => {
    const tracks = [
      makeTrack({
        id: '1',
        album_artist: 'Elton John',
        album_artist_sort: 'Elton John',
      }),
      makeTrack({
        id: '2',
        album_artist: 'The Beatles',
        album_artist_sort: 'Beatles',
      }),
      makeTrack({
        id: '3',
        album_artist: 'Édith Piaf',
        album_artist_sort: 'Édith Piaf',
      }),
      makeTrack({
        id: '4',
        album_artist: 'Daft Punk',
        album_artist_sort: 'Daft Punk',
      }),
    ];

    const asc = sortTracks(tracks, getSortOrder('Artist'), 'Asc');
    expect(asc.map((t) => t.album_artist)).toStrictEqual([
      'The Beatles',
      'Daft Punk',
      'Édith Piaf',
      'Elton John',
    ]);

    const dsc = sortTracks(tracks, getSortOrder('Artist'), 'Dsc');
    expect(dsc.map((t) => t.album_artist)).toStrictEqual([
      'Elton John',
      'Édith Piaf',
      'Daft Punk',
      'The Beatles',
    ]);
  });
});

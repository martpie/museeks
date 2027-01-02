import { describe, expect, test } from 'vite-plus/test';

import type { Track } from '../../generated/typings';
import {
  filterTracks,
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

  test('keeps compilation tracks grouped by album_artist_sort rather than splitting by track artist', () => {
    const tracks = [
      makeTrack({
        id: '1',
        title: 'All Star',
        album: 'Shrek OST',
        artists: ['Smash Mouth'],
        album_artist: 'Various Artists',
        album_artist_sort: 'Various Artists',
        track_no: 2,
        is_compilation: true,
      }),
      makeTrack({
        id: '2',
        title: 'One More Time',
        album: 'Discovery',
        artists: ['Daft Punk'],
        album_artist: 'Daft Punk',
        album_artist_sort: 'Daft Punk',
        is_compilation: false,
      }),
      makeTrack({
        id: '3',
        title: 'Stay Home',
        album: 'Shrek OST',
        artists: ['Self'],
        album_artist: 'Various Artists',
        album_artist_sort: 'Various Artists',
        track_no: 1,
        is_compilation: true,
      }),
    ];

    const asc = sortTracks(tracks, getSortOrder('Artist'), 'Asc');
    expect(asc.map((t) => t.id)).toStrictEqual(['2', '3', '1']);
  });
});

describe('filterTracks', () => {
  const tracks = [
    makeTrack({
      id: '1',
      title: 'Café Bleu',
      album: 'L’Été',
      artists: ['Édith Piaf'],
      genres: ['Chanson'],
    }),
    makeTrack({
      id: '2',
      title: 'Straße',
      album: 'Kraftwerk',
      artists: ['Autobahn'],
      genres: ['Synth-Pop', 'Electronic'],
    }),
  ];

  test('returns the original array untouched when search is empty', () => {
    expect(filterTracks(tracks, '')).toBe(tracks);
  });

  test('matches accent-folded title, album, artists, and genres', () => {
    expect(filterTracks(tracks, 'cafe').map((t) => t.id)).toStrictEqual(['1']);
    expect(filterTracks(tracks, 'ete').map((t) => t.id)).toStrictEqual(['1']);
    expect(filterTracks(tracks, 'edith').map((t) => t.id)).toStrictEqual(['1']);
    expect(filterTracks(tracks, 'strasse').map((t) => t.id)).toStrictEqual([
      '2',
    ]);
    expect(filterTracks(tracks, 'electronic').map((t) => t.id)).toStrictEqual([
      '2',
    ]);
    expect(filterTracks(tracks, 'nonexistent')).toStrictEqual([]);
  });
});

describe('sortTracks across all columns', () => {
  const tracks = [
    makeTrack({
      id: '1',
      title: 'Écho',
      album: 'Zebra',
      album_artist: 'Bravo',
      album_artist_sort: 'Bravo',
      duration: 240,
      genres: ['Rock'],
      disk_no: 2,
      track_no: 1,
    }),
    makeTrack({
      id: '2',
      title: 'Alpha',
      album: 'Alpha Album',
      album_artist: 'Alpha Artist',
      album_artist_sort: 'Alpha Artist',
      duration: 120,
      genres: ['Blues'],
      disk_no: 1,
      track_no: 2,
    }),
    makeTrack({
      id: '3',
      title: 'Beta',
      album: 'Alpha Album',
      album_artist: 'Alpha Artist',
      album_artist_sort: 'Alpha Artist',
      duration: 120,
      genres: ['Jazz'],
      disk_no: 1,
      track_no: 1,
    }),
  ];

  test('sorts by Title, Duration, Album, and Genre with disk_no and track_no tie-breaking', () => {
    expect(
      sortTracks(tracks, getSortOrder('Title'), 'Asc').map((t) => t.id),
    ).toStrictEqual(['2', '3', '1']);
    expect(
      sortTracks(tracks, getSortOrder('Title'), 'Dsc').map((t) => t.id),
    ).toStrictEqual(['1', '3', '2']);

    expect(
      sortTracks(tracks, getSortOrder('Duration'), 'Asc').map((t) => t.id),
    ).toStrictEqual(['3', '2', '1']);
    expect(
      sortTracks(tracks, getSortOrder('Duration'), 'Dsc').map((t) => t.id),
    ).toStrictEqual(['1', '3', '2']);

    expect(
      sortTracks(tracks, getSortOrder('Album'), 'Asc').map((t) => t.id),
    ).toStrictEqual(['3', '2', '1']);
    expect(
      sortTracks(tracks, getSortOrder('Album'), 'Dsc').map((t) => t.id),
    ).toStrictEqual(['1', '3', '2']);

    expect(
      sortTracks(tracks, getSortOrder('Genre'), 'Asc').map((t) => t.id),
    ).toStrictEqual(['2', '3', '1']);
    expect(
      sortTracks(tracks, getSortOrder('Genre'), 'Dsc').map((t) => t.id),
    ).toStrictEqual(['1', '3', '2']);
  });
});

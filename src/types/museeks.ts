import type { QueueOrigin, Track } from '../generated/typings';

export type { QueueOrigin };

/**
 * Themes
 */
export interface Theme {
  _id: string;
  name: string;
  themeSource: 'light' | 'dark';
  variables: Record<string, string>;
}

/**
 * APIs Helpers
 */
export type API<
  // oxlint-disable-next-line typescript/no-redundant-type-constituents - this is alright
  T extends { api: Record<string, (...args: any[]) => Promise<any> | any> },
> = T;

/**
 * Misc Helpers
 */
type StringableKey<T> = T extends readonly unknown[]
  ? number extends T['length']
    ? number
    : `${number}`
  : string | number;

export type Path<T> = T extends object
  ? {
      [P in keyof T & StringableKey<T>]: `${P}` | `${P}.${Path<T[P]>}`;
    }[keyof T & StringableKey<T>]
  : never;

/**
 * Fields allowed to be mutated when editing a track
 */
export type TrackMutation = Pick<
  Track,
  | 'title'
  | 'artists'
  | 'album'
  | 'album_artist'
  | 'album_artist_sort'
  | 'genres'
  | 'year'
  | 'track_no'
  | 'track_of'
  | 'disk_no'
  | 'disk_of'
  | 'is_compilation'
>;

/**
 * A common interface used by TrackList to be able to control custom children
 * layouts
 */
export type TrackListVirtualizer = {
  scrollElement: HTMLDivElement | null;
  scrollToIndex: (index: number, options?: ScrollIntoViewOptions) => void;
};

/**
 * Information about a list of tracks (count + duration)
 */
export type TrackListStatusInfo = {
  count: number;
  duration: number;
};

import { useLingui } from '@lingui/react/macro';
import * as stylex from '@stylexjs/stylex';
import { useState } from 'react';

import type { CoverResolution, Track } from '../generated/typings';
import { getCoverUrl } from '../lib/cover';
import useLibraryStore from '../lib/store';
import Icon, { type IconSize } from './Icon';

type Props = {
  track: Track;
  resolution?: CoverResolution;
  noHorizontalBorder?: boolean;
  iconSize?: IconSize;
};

type DisplayState = {
  src: string | null;
  fadeIn: boolean;
};

export default function Cover(props: Props) {
  const { t } = useLingui();
  const coverCacheVersion = useLibraryStore((state) => state.coverCacheVersion);
  const src = getCoverUrl(
    props.track.id,
    props.resolution ?? 'default',
    coverCacheVersion,
  );

  // Keep the last loaded cover visible while a new track's cover loads so
  // switching tracks (especially within the same album) never flashes the
  // placeholder note. Only drop back to the placeholder if the new cover fails.
  const [display, setDisplay] = useState<DisplayState>({
    src: null,
    fadeIn: false,
  });
  const [failedSrc, setFailedSrc] = useState<string | null>(null);

  const isFailed = src === null || failedSrc === src;
  const activeDisplayedSrc = isFailed ? null : display.src;
  const isCurrentLoaded = src !== null && activeDisplayedSrc === src;
  const previousSrc =
    activeDisplayedSrc !== null && activeDisplayedSrc !== src
      ? activeDisplayedSrc
      : null;
  const hasVisibleCover = activeDisplayedSrc !== null;
  const shouldRenderCurrent = !isFailed;

  const markLoaded = (loadedUrl: string) => {
    setFailedSrc(null);
    setDisplay((prev) =>
      prev.src === loadedUrl
        ? prev
        : { src: loadedUrl, fadeIn: prev.src === null },
    );
  };

  return (
    <div {...stylex.props(styles.aspectRatio)}>
      <div
        {...stylex.props(
          styles.cover,
          hasVisibleCover && styles.noBorder,
          !hasVisibleCover &&
            props.noHorizontalBorder &&
            styles.noHorizontalBorder,
        )}
      >
        <div {...stylex.props(styles.note)}>
          <Icon name="musicalNotes" size={props.iconSize} />
        </div>
        {previousSrc !== null && (
          <img
            src={previousSrc}
            alt=""
            draggable={false}
            aria-hidden={true}
            {...stylex.props(styles.image, styles.visible)}
          />
        )}
        {shouldRenderCurrent && (
          <img
            key={src}
            ref={(img) => {
              if (
                img?.complete &&
                img.naturalWidth > 0 &&
                display.src !== src
              ) {
                markLoaded(src);
              }
            }}
            src={src}
            alt={t`Album cover`}
            loading="lazy"
            decoding="async"
            draggable={false}
            aria-hidden={!isCurrentLoaded}
            onLoad={() => markLoaded(src)}
            onError={() => {
              setFailedSrc(src);
              setDisplay({ src: null, fadeIn: false });
            }}
            {...stylex.props(
              styles.image,
              isCurrentLoaded && styles.visible,
              isCurrentLoaded && display.fadeIn && styles.fadeIn,
            )}
          />
        )}
      </div>
    </div>
  );
}

const styles = stylex.create({
  aspectRatio: {
    aspectRatio: '1',
  },
  cover: {
    width: '100%',
    height: '100%',
    textAlign: 'center',
    display: 'flex',
    alignItems: 'center',
    justifyContent: 'center',
    boxSizing: 'border-box',
    backgroundColor: 'var(--cover-bg)',
    position: 'relative',
    borderWidth: '1px',
    borderStyle: 'solid',
    borderColor: 'var(--border-color)',
  },
  image: {
    position: 'absolute',
    width: '100%',
    height: '100%',
    objectFit: 'cover',
    opacity: 0,
    transition: 'none',
  },
  visible: {
    opacity: 1,
  },
  fadeIn: {
    transition: '0.2s ease-in-out',
  },
  noBorder: {
    borderWidth: '0',
    borderStyle: 'none',
  },
  noHorizontalBorder: {
    borderTopWidth: 0,
    borderBottomWidth: 0,
  },
  note: {
    color: 'var(--text-muted)',
    fontSize: '1rem',
    lineHeight: 1,
  },
});

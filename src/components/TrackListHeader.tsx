import { useLingui } from '@lingui/react/macro';
import * as stylex from '@stylexjs/stylex';

import TrackListHeaderCell from './TrackListHeaderCell';

type Props = {
  ref?: React.Ref<HTMLDivElement>;
  sortable?: boolean;
};

export default function TrackListHeader({ ref, sortable = true }: Props) {
  const { t } = useLingui();

  return (
    <div
      ref={ref}
      {...stylex.props(styles.trackListHeader)}
      role="group"
      aria-label={t`Track list sorting options`}
    >
      <TrackListHeaderCell
        xstyle={styles.cellTrackPlaying}
        title="&nbsp;"
        sortBy={null}
      />
      <TrackListHeaderCell
        xstyle={styles.cellTrack}
        title={t`Title`}
        sortBy={sortable ? 'Title' : null}
      />
      <TrackListHeaderCell
        xstyle={styles.cellDuration}
        title={t`Duration`}
        sortBy={sortable ? 'Duration' : null}
      />
      <TrackListHeaderCell
        xstyle={styles.cellArtist}
        title={t`Artist`}
        sortBy={sortable ? 'Artist' : null}
      />
      <TrackListHeaderCell
        xstyle={styles.cellAlbum}
        title={t`Album`}
        sortBy={sortable ? 'Album' : null}
      />
      <TrackListHeaderCell
        xstyle={styles.cellGenre}
        title={t`Genre`}
        sortBy={sortable ? 'Genre' : null}
      />
    </div>
  );
}

const styles = stylex.create({
  trackListHeader: {
    borderBottomWidth: '1px',
    borderBottomStyle: 'solid',
    borderBottomColor: 'var(--border-color)',
    color: 'var(--tracks-header-color)',
    backgroundColor: 'var(--tracks-header-bg)',
    display: 'flex',
    flexShrink: 0,
    width: '100%',
  },
  cellTrackPlaying: {
    width: '30px',
  },
  cellTrack: {
    flexGrow: 1,
    flexShrink: 1,
    flexBasis: '0%',
  },
  cellDuration: {
    width: '7%',
    minWidth: '70px',
  },
  cellArtist: {
    width: '20%',
  },
  cellAlbum: {
    width: '20%',
  },
  cellGenre: {
    width: '20%',
  },
});

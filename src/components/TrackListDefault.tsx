import { DndContext, type DragEndEvent } from '@dnd-kit/core';
import { restrictToVerticalAxis } from '@dnd-kit/modifiers';
import {
  SortableContext,
  verticalListSortingStrategy,
} from '@dnd-kit/sortable';
import { useLingui } from '@lingui/react/macro';
import * as stylex from '@stylexjs/stylex';
import { useVirtualizer } from '@tanstack/react-virtual';
import {
  useCallback,
  useId,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
} from 'react';
import type React from 'react';

import Scrollable from '../elements/Scrollable';
import type { Track } from '../generated/typings';
import useDndSensors from '../hooks/useDnDSensors';
import usePlayingTrackID from '../hooks/usePlayingTrackID';
import type { TrackListVirtualizer } from '../types/museeks';
import TrackListHeader from './TrackListHeader';
import TrackRow, { type TrackRowEvents } from './TrackRow';

const DND_MODIFIERS = [restrictToVerticalAxis];

/** ----------------------------------------------------------------------------
 * List-based layout for TrackList:
 *  - Uses a Virtual List
 *  - Reorderable if needed (for playlists)
 * -------------------------------------------------------------------------- */

type Props = {
  ref: React.RefObject<TrackListVirtualizer | null>;
  tracks: Track[];
  reorderable?: boolean;
  selectedTracks: Set<string>;
  activeTrackID: string | null;
  initialOffset: number;
  rowHeight: number;
  onReorder?: (tracks: Track[]) => void;
} & TrackRowEvents;

export default function TrackListDefault(props: Props) {
  const {
    ref,
    tracks,
    reorderable,
    selectedTracks,
    activeTrackID,
    initialOffset,
    rowHeight,
    onReorder,
    onTrackSelect,
    onContextMenu,
    onPlaybackStart,
  } = props;

  const { t } = useLingui();
  const listId = useId();

  const trackPlayingID = usePlayingTrackID();
  const headerRef = useRef<HTMLDivElement>(null);
  const innerScrollableRef = useRef<HTMLDivElement>(null);
  const rowsRef = useRef<HTMLUListElement>(null);

  useLayoutEffect(() => {
    const scrollEl = innerScrollableRef.current;
    const headerEl = headerRef.current;
    if (!scrollEl || !headerEl) {
      return;
    }

    const updateHeaderPadding = () => {
      const width = scrollEl.offsetWidth - scrollEl.clientWidth;
      headerEl.style.paddingRight = width > 0 ? `${width}px` : '';
    };

    updateHeaderPadding();

    const observer = new ResizeObserver(updateHeaderPadding);
    observer.observe(scrollEl);
    if (rowsRef.current) {
      observer.observe(rowsRef.current);
    }

    return () => {
      observer.disconnect();
    };
  }, []);

  const virtualizer = useVirtualizer({
    count: tracks.length,
    initialOffset,
    overscan: 20,
    getScrollElement: () => innerScrollableRef.current,
    estimateSize: () => rowHeight,
    getItemKey: (index) => tracks[index].id,
  });

  // Passes the ref back to the master component for interaction with the
  // scrollable view
  useImperativeHandle(ref, () => {
    return {
      scrollElement: innerScrollableRef.current,
      scrollToIndex: (index) => {
        virtualizer.scrollToIndex(index);
      },
    } satisfies TrackListVirtualizer;
  }, [virtualizer]);

  /**
   * Playlist tracks re-order events handlers
   */
  const sensors = useDndSensors();
  const dndId = useId();

  const onDragEnd = useCallback(
    (event: DragEndEvent) => {
      const {
        active, // dragged item
        over, // on which item it was dropped
      } = event;

      // The item was dropped either nowhere, or on the same item
      if (over == null || active.id === over.id || !onReorder) {
        return;
      }

      const activeIndex = tracks.findIndex((track) => track.id === active.id);
      const overIndex = tracks.findIndex((track) => track.id === over.id);

      const newTracks = [...tracks];

      const movedTrack = newTracks.splice(activeIndex, 1)[0]; // Remove active track
      newTracks.splice(overIndex, 0, movedTrack); // Move it to where the user dropped it

      onReorder(newTracks);
    },
    [onReorder, tracks],
  );

  const virtualItems = virtualizer.getVirtualItems();
  const isActiveTrackMounted =
    activeTrackID != null &&
    virtualItems.some((item) => tracks[item.index]?.id === activeTrackID);

  return (
    <DndContext
      onDragEnd={onDragEnd}
      id={dndId}
      modifiers={DND_MODIFIERS}
      sensors={sensors}
    >
      <TrackListHeader ref={headerRef} sortable={!reorderable} />

      <Scrollable
        ref={innerScrollableRef}
        role="listbox"
        tabIndex={0}
        aria-multiselectable="true"
        aria-label={t`Track list`}
        aria-activedescendant={
          isActiveTrackMounted ? `${listId}-${activeTrackID}` : undefined
        }
      >
        {/* The large inner element to hold all of the items */}
        <ul
          ref={rowsRef}
          {...stylex.props(styles.rows)}
          style={{
            height: `${virtualizer.getTotalSize()}px`,
          }}
        >
          <SortableContext
            items={tracks}
            strategy={verticalListSortingStrategy}
          >
            {/* Only the visible items in the virtualizer, manually positioned to be in view */}
            {virtualItems.map((virtualItem) => {
              const track = tracks[virtualItem.index];
              return (
                <TrackRow
                  key={virtualItem.key}
                  id={`${listId}-${track.id}`}
                  selected={selectedTracks.has(track.id)}
                  track={track}
                  isPlaying={trackPlayingID === track.id}
                  index={virtualItem.index}
                  totalTracks={tracks.length}
                  onTrackSelect={onTrackSelect}
                  onContextMenu={onContextMenu}
                  onPlaybackStart={onPlaybackStart}
                  draggable={reorderable}
                  hasSelectedAbove={
                    virtualItem.index > 0 &&
                    selectedTracks.has(tracks[virtualItem.index - 1].id)
                  }
                  style={{
                    position: 'absolute',
                    left: 0,
                    width: '100%',
                    height: `${virtualItem.size}px`,
                    // Intentionally not translateY, as it would create another paint
                    // layer where every row would cover elements from the previous one.
                    // This would typically prevent the drop effect to be properly displayed
                    // when reordering a playlist
                    top: `${virtualItem.start}px`,
                    zIndex: 1,
                  }}
                />
              );
            })}
          </SortableContext>
        </ul>
      </Scrollable>
    </DndContext>
  );
}

const styles = stylex.create({
  rows: {
    width: '100%',
    position: 'relative',
    listStyle: 'none',
    padding: 0,
    margin: 0,
  },
});

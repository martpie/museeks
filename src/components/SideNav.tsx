import { NavigationMenu } from '@base-ui/react/navigation-menu';
import * as stylex from '@stylexjs/stylex';
import { useNavigate } from '@tanstack/react-router';
import { groupBy } from 'lodash-es';
import React, {
  createContext,
  useCallback,
  useId,
  useMemo,
  useRef,
} from 'react';

import Flexbox from '../elements/Flexbox';
import Scrollable from '../elements/Scrollable';
import { stripAccents } from '../lib/utils-library';
import type { SideNavLinkProps } from './SideNavLink';

export const SideNavIdContext = createContext<string | null>(null);

type Props = {
  children: Array<React.ReactElement<SideNavLinkProps>>;
  title: string;
  activeId?: string;
  actions?: React.ReactNode;
  bottomContent?: React.ReactNode;
};

export default function SideNav(props: Props) {
  const { activeId } = props;
  const scrollRef = useRef<HTMLDivElement>(null);
  const navId = useId();
  const navigate = useNavigate();

  // Group children by first character and precompute flat order + O(1) lookup map
  const { groupedChildren, orderedItems, itemIndexById } = useMemo(() => {
    const groups = groupBy(props.children, (child) => {
      const stripped = stripAccents(child.props.label[0]).toUpperCase();
      const code = stripped.charCodeAt(0);

      // Group under # if the first character is not a letter
      return code >= 65 && code <= 90 ? stripped : '#';
    });

    const items: Array<{
      id: string;
      linkOptions: SideNavLinkProps['linkOptions'];
    }> = [];

    for (const group of Object.values(groups)) {
      for (const child of group) {
        items.push({
          id: child.props.id,
          linkOptions: child.props.linkOptions,
        });
      }
    }

    if (
      React.isValidElement<SideNavLinkProps>(props.bottomContent) &&
      'linkOptions' in props.bottomContent.props
    ) {
      items.push({
        id: props.bottomContent.props.id,
        linkOptions: props.bottomContent.props.linkOptions,
      });
    }

    const indexById = new Map(items.map((item, index) => [item.id, index]));

    return {
      groupedChildren: groups,
      orderedItems: items,
      itemIndexById: indexById,
    };
  }, [props.children, props.bottomContent]);

  const onClick = useCallback((event: React.MouseEvent<HTMLDivElement>) => {
    if ((event.target as HTMLElement).closest('a') !== null) {
      event.currentTarget.focus();
    }
  }, []);

  const onKeyDown = useCallback(
    (event: React.KeyboardEvent<HTMLDivElement>) => {
      if (
        (event.target as HTMLElement).closest('input, textarea, select') !==
        null
      ) {
        return;
      }

      if (
        event.key !== 'ArrowDown' &&
        event.key !== 'ArrowUp' &&
        event.key !== 'Home' &&
        event.key !== 'End'
      ) {
        return;
      }

      if (orderedItems.length === 0) {
        return;
      }

      event.preventDefault();

      const activeIndex =
        activeId != null ? (itemIndexById.get(activeId) ?? -1) : -1;

      let nextIndex: number;
      switch (event.key) {
        case 'ArrowDown':
          nextIndex =
            activeIndex === -1
              ? 0
              : Math.min(orderedItems.length - 1, activeIndex + 1);
          break;
        case 'ArrowUp':
          nextIndex = activeIndex === -1 ? 0 : Math.max(0, activeIndex - 1);
          break;
        case 'Home':
          nextIndex = 0;
          break;
        case 'End':
          nextIndex = orderedItems.length - 1;
          break;
      }

      const target = orderedItems[nextIndex];
      if (target && nextIndex !== activeIndex) {
        void navigate(target.linkOptions);
        document
          .getElementById(`${navId}-${target.id}`)
          ?.scrollIntoView({ block: 'nearest' });
      }
    },
    [activeId, itemIndexById, navigate, navId, orderedItems],
  );

  return (
    <div {...stylex.props(styles.nav)} data-museeks-list>
      <Flexbox gap={8} align="center" xstyle={styles.header}>
        <h4 {...stylex.props(styles.title)}>{props.title}</h4>
        <div {...stylex.props(styles.actions)}>{props.actions}</div>
      </Flexbox>
      <SideNavIdContext value={navId}>
        <Scrollable
          ref={scrollRef}
          tabIndex={0}
          onClick={onClick}
          onKeyDown={onKeyDown}
          xstyle={styles.scrollable}
        >
          <NavigationMenu.Root orientation="vertical" aria-label={props.title}>
            <NavigationMenu.List {...stylex.props(styles.content)}>
              {Object.entries(groupedChildren).map(([letter, children]) => {
                return (
                  <React.Fragment key={letter}>
                    <h5 {...stylex.props(styles.letter)}>{letter}</h5>
                    <div {...stylex.props(styles.items)}>{children}</div>
                  </React.Fragment>
                );
              })}
              {props.bottomContent && (
                <>
                  {/** should probably be a prop */}
                  <div {...stylex.props(styles.letter)}>///</div>
                  {props.bottomContent}
                </>
              )}
            </NavigationMenu.List>
          </NavigationMenu.Root>
        </Scrollable>
      </SideNavIdContext>
    </div>
  );
}

const styles = stylex.create({
  nav: {
    display: 'flex',
    flexFlow: 'column',
    flexShrink: 0,
    width: '220px',
    borderRightWidth: '1px',
    borderRightStyle: 'solid',
    borderRightColor: 'var(--border-color)',
    backgroundColor: 'var(--sidebar-bg)',
    height: '100%',
    position: 'relative',
  },
  header: {
    flexShrink: 0,
    backgroundColor: 'var(--sidebar-bg)',
  },
  scrollable: {
    scrollPaddingTop: '28px',
  },
  actions: {
    alignItems: 'stretch',
    marginRight: '8px',
  },
  title: {
    marginBlock: '10px',
    marginInline: '12px',
    fontSize: '0.875rem',
    fontWeight: 'bold',
    color: 'var(--text-muted)',
    flexGrow: 1,
    flexShrink: 1,
    flexBasis: '0%',
  },
  content: {
    flexGrow: 1,
    flexShrink: 1,
    flexBasis: 'auto',
    display: 'flex',
    flexDirection: 'column',
    listStyle: 'none',
    padding: 0,
    margin: 0,
  },
  letter: {
    display: 'block',
    margin: 0,
    fontSize: 'inherit',
    paddingBlock: '8px',
    paddingInline: '12px',
    textTransform: 'uppercase',
    fontWeight: 'bolder',
    position: 'sticky',
    top: 0,
    backgroundColor: 'var(--sidebar-bg)',
    color: 'var(--text-muted)',
  },
  items: {
    display: 'block',
    marginBottom: '12px',
  },
});

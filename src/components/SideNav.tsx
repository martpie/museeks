import { NavigationMenu } from '@base-ui/react/navigation-menu';
import * as stylex from '@stylexjs/stylex';
import { groupBy } from 'lodash-es';
import React, { useCallback, useMemo, useRef } from 'react';

import Flexbox from '../elements/Flexbox';
import Scrollable from '../elements/Scrollable';
import { stripAccents } from '../lib/utils-library';
import type { SideNavLinkProps } from './SideNavLink';

type Props = {
  children: Array<React.ReactElement<SideNavLinkProps>>;
  title: string;
  actions?: React.ReactNode;
  bottomContent?: React.ReactNode;
};

function findLink(
  start: Element | null,
  direction: 'next' | 'prev',
): HTMLAnchorElement | null {
  let item = start;

  while (item) {
    const link = item.querySelector<HTMLAnchorElement>('a[href]');
    if (link) {
      return link;
    }
    item =
      direction === 'next'
        ? item.nextElementSibling
        : item.previousElementSibling;
  }

  return null;
}

export default function SideNav(props: Props) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const listRef = useRef<HTMLUListElement>(null);
  const activeLinkRef = useRef<HTMLAnchorElement | null>(null);

  // Let's group the children by first character
  const groupedChildren = useMemo(() => {
    const groups = groupBy(props.children, (child) => {
      const stripped = stripAccents(child.props.label[0]).toUpperCase();
      const code = stripped.charCodeAt(0);

      // Group under # if the first character is not a letter
      return code >= 65 && code <= 90 ? stripped : '#';
    });

    return groups;
  }, [props.children]);

  const onClick = useCallback((event: React.MouseEvent<HTMLDivElement>) => {
    const clickedLink = (event.target as HTMLElement).closest('a');
    if (clickedLink !== null) {
      activeLinkRef.current = clickedLink;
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

      const listEl = listRef.current;
      if (!listEl) {
        return;
      }

      event.preventDefault();

      const cached = activeLinkRef.current;
      const activeLink =
        cached?.isConnected && cached.dataset.status === 'active'
          ? cached
          : listEl.querySelector<HTMLAnchorElement>('a[data-status="active"]');

      let targetLink: HTMLAnchorElement | null = null;
      switch (event.key) {
        case 'ArrowDown':
          targetLink = activeLink
            ? findLink(
                activeLink.parentElement?.nextElementSibling ?? null,
                'next',
              )
            : findLink(listEl.firstElementChild, 'next');
          break;
        case 'ArrowUp':
          targetLink = activeLink
            ? findLink(
                activeLink.parentElement?.previousElementSibling ?? null,
                'prev',
              )
            : findLink(listEl.firstElementChild, 'next');
          break;
        case 'Home':
          targetLink = findLink(listEl.firstElementChild, 'next');
          break;
        case 'End':
          targetLink = findLink(listEl.lastElementChild, 'prev');
          break;
      }

      if (targetLink && targetLink !== activeLink) {
        activeLinkRef.current = targetLink;
        targetLink.click();
        targetLink.scrollIntoView({ block: 'nearest' });
        event.currentTarget.focus();
      }
    },
    [],
  );

  return (
    <div {...stylex.props(styles.nav)} data-museeks-list>
      <Flexbox gap={8} align="center" xstyle={styles.header}>
        <h4 {...stylex.props(styles.title)}>{props.title}</h4>
        <div {...stylex.props(styles.actions)}>{props.actions}</div>
      </Flexbox>
      <Scrollable
        ref={scrollRef}
        tabIndex={0}
        onClick={onClick}
        onKeyDown={onKeyDown}
        xstyle={styles.scrollable}
      >
        <NavigationMenu.Root orientation="vertical" aria-label={props.title}>
          <NavigationMenu.List ref={listRef} {...stylex.props(styles.content)}>
            {Object.entries(groupedChildren).map(([letter, children]) => {
              return (
                <React.Fragment key={letter}>
                  <h5 {...stylex.props(styles.letter)}>{letter}</h5>
                  {children}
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
    marginTop: {
      default: '12px',
      ':first-child': 0,
    },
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
});

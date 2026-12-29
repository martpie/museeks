import * as stylex from '@stylexjs/stylex';
import type React from 'react';

type Props = {
  children: React.ReactNode;
  ref: React.Ref<HTMLDivElement>;
  xstyle?: stylex.CompiledStyles;
} & React.HTMLAttributes<HTMLDivElement>;

export default function Scrollable(props: Props) {
  const { children, ref, xstyle, ...rest } = props;

  return (
    <div {...stylex.props(styles.wrapper)}>
      <div
        {...stylex.props(styles.scrollable, xstyle, stylex.defaultMarker())}
        ref={ref}
        {...rest}
      >
        {children}
      </div>
      <div aria-hidden="true" {...stylex.props(styles.focusRing)} />
    </div>
  );
}

const styles = stylex.create({
  wrapper: {
    position: 'relative',
    display: 'flex',
    flexDirection: 'column',
    flexGrow: 1,
    flexShrink: 1,
    flexBasis: 'auto',
    minHeight: 0,
  },
  scrollable: {
    overflowY: 'auto',
    flexGrow: 1,
    flexShrink: 1,
    flexBasis: 'auto',
    minHeight: 0,
    outline: {
      ':focus-visible': 'none',
    },
  },
  focusRing: {
    position: 'absolute',
    inset: 0,
    pointerEvents: 'none',
    zIndex: 10,
    borderWidth: '2px',
    borderColor: 'var(--focus-color)',
    borderStyle: {
      default: 'none',
      [stylex.when.siblingBefore(':focus-visible')]: 'solid',
      [stylex.when.siblingBefore(':has(a:focus-visible)')]: 'solid',
    },
  },
});

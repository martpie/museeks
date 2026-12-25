import { lingui } from '@lingui/vite-plugin';
import stylex from '@stylexjs/unplugin';
import { tanstackRouter } from '@tanstack/router-plugin/vite';
import react from '@vitejs/plugin-react';
import browserslist from 'browserslist';
import { browserslistToTargets } from 'lightningcss';
import svgr from 'vite-plugin-svgr';
import { defineConfig, type PluginOption } from 'vite-plus';

const CSS_TARGETS = browserslistToTargets(
  browserslist(['edge >=115', 'chrome >=115', 'safari >=13']),
);

export const VITE_PLUGINS: PluginOption[] = [
  stylex.vite({
    useCSSLayers: false, // Ideally true, but this creates issues with global styles
    propertyValidationMode: 'throw',
    // Stylex is not well integrated in the Vite CSS pipeline
    // https://github.com/facebook/stylex/issues/1378
    lightningcssOptions: {
      minify: true,
      targets: CSS_TARGETS,
    },
  }),
  lingui({ macroTransform: true }),
  tanstackRouter({
    target: 'react',
    generatedRouteTree: './src/generated/route-tree.ts',
    autoCodeSplitting: true,
  }),
  react({ compiler: true }),
  svgr(),
];

// https://vitejs.dev/config/
export default defineConfig({
  test: {
    // Vitest v4 compatibility: preserve mock call history.
    // Remove after tests no longer rely on calls from setup or earlier tests.
    // https://viteplus.dev/guide/vitest-v5#remove-unneeded-compatibility-settings
    // https://vitest.dev/guide/migration/#clearmocks-is-enabled-by-default
    clearMocks: false,
  },
  plugins: VITE_PLUGINS,

  build: {
    target: ['edge115', 'chrome115', 'safari13'],
    cssMinify: 'lightningcss',
  },
  css: {
    transformer: 'lightningcss',
    lightningcss: {
      targets: CSS_TARGETS,
    },
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      // 3. tell vite to ignore watching `src-tauri`
      ignored: [
        '**/src-tauri/**',
        '**/release/**',
        '**/.flatpak-builder/**',
        '**/.tanstack/**',
      ],
    },
  },

  // Vite+ config
  fmt: {
    printWidth: 80,
    singleQuote: true,
    overrides: [
      {
        files: ['*.css'],
        options: {
          singleQuote: false,
        },
      },
    ],
    experimentalSortPackageJson: false,
    experimentalSortImports: {
      newlinesBetween: true,
      partitionByComment: true,
      groups: [
        ['value-builtin', 'type-builtin'],
        ['value-external', 'value-internal', 'type-external', 'type-internal'],
        [
          'value-parent',
          'value-sibling',
          'value-index',
          'type-parent',
          'type-sibling',
          'type-index',
        ],
        ['style'],
      ],
    },
    ignorePatterns: [
      '**/node_modules',
      '**/dist',
      '**/src/generated/**/*.ts',
      '**/src-tauri/target/**/*',
      '**/src-tauri/gen/**/*',
    ],
  },
  lint: {
    plugins: [
      'eslint',
      'typescript',
      'unicorn',
      'react',
      'react-perf',
      'oxc',
      'import',
      'jsx-a11y',
      'promise',
      'vitest',
    ],
    jsPlugins: ['@stylexjs/eslint-plugin'],
    ignorePatterns: [
      '**/node_modules',
      '**/dist',
      '**/src/generated/**/*.ts',
      '**/src-tauri/target/**/*',
      '**/src-tauri/gen/**/*',
    ],
    rules: {
      'typescript/no-floating-promises': [
        'warn',
        {
          allowForKnownSafeCalls: [
            {
              from: 'package',
              name: ['trace', 'debug', 'info', 'warn', 'error'],
              package: '@tauri-apps/plugin-log',
            },
          ],
        },
      ],
      '@stylexjs/valid-styles': 'error',
      '@stylexjs/no-unused': 'error',
      '@stylexjs/valid-shorthands': 'error',
      '@stylexjs/enforce-extension': 'error',
      '@stylexjs/no-legacy-contextual-styles': 'error',
      '@stylexjs/sort-keys': 'off',
    },
    options: {
      typeAware: true,
      typeCheck: true,
    },
  },
});

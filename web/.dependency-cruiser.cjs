/** @type {import('dependency-cruiser').IConfiguration} */
module.exports = {
  forbidden: [
    {
      name: 'no-circular',
      comment: 'Modules must not depend on each other in a cycle.',
      severity: 'error',
      from: {},
      to: { circular: true },
    },
    {
      name: 'lib-no-routes',
      comment: 'Library code must not import routes; routes compose the library.',
      severity: 'error',
      from: { path: '^src/lib/' },
      to: { path: '^src/routes/' },
    },
    {
      name: 'components-no-app-modules',
      comment: 'Components stay free of $app/* imports so they render anywhere (kit, tests).',
      severity: 'error',
      from: { path: '^src/lib/components/', pathNot: '\\.test\\.ts$' },
      to: { path: '^\\$app/' },
    },
    {
      name: 'components-no-pwa-or-navigation',
      comment: 'Components are presentational; the shell wires the PWA layer and navigation.',
      severity: 'error',
      from: { path: '^src/lib/components/' },
      to: { path: '^src/lib/(pwa|navigation)/' },
    },
  ],
  options: {
    doNotFollow: { path: 'node_modules' },
    exclude: { path: '^src/lib/proto/' },
    tsConfig: { fileName: 'tsconfig.json' },
    enhancedResolveOptions: { extensions: ['.ts', '.js', '.svelte'] },
  },
};

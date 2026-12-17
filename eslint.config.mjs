import antfu from '@antfu/eslint-config'

export default antfu({
  test: false,
  vue: true,
  typescript: true,
  rules: {
    'antfu/reasonable-newline': 'off',
    // Avoid catalog mutation from the rule's fix callback during ordinary lint.
    'pnpm/json-enforce-catalog': 'off',
  },
  ignores: [
    // Root dotfiles are editor, sandbox or tool files; some are unreadable for the user.
    '.*',
    '!.pnpmfile.cjs',
    '.nuxt/**',
    '.output/**',
    'src-tauri/target/**',
    'src-tauri/gen/**',
    'app/assets/theme.css',
  ],
}, {
  files: ['pnpm-workspace.yaml'],
  rules: {
    // Validate the supported pnpm 10.28 settings instead of newer defaults.
    // minimumReleaseAge is owned by this project's pnpm-workspace.yaml, not repeated here.
    'pnpm/yaml-enforce-settings': ['error', { settings: { onlyBuiltDependencies: [] } }],
  },
})

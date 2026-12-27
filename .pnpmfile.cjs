// pnpm 10.28.2 applies extraEnv to lifecycle scripts and exec, including filters
// and recursive runs. Keep these opt-outs independent of the caller's shell.
module.exports = {
  hooks: {
    updateConfig(config) {
      return {
        ...config,
        extraEnv: {
          ...config.extraEnv,
          DO_NOT_TRACK: '1',
          NUXT_TELEMETRY_DISABLED: '1',
        },
      }
    },
  },
}

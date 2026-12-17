import { defineConfig, presetWind3 } from 'unocss'

/**
 * Colors read the CSS variables of `app/assets/theme.css`, so light and dark mode
 * need no variants. The `<alpha-value>` placeholder makes opacity modifiers
 * such as `bg-primary/10` work on a variable.
 */
const paint = (variable: string) => `color-mix(in oklab, var(--${variable}) calc(<alpha-value> * 100%), transparent)`

/** A status color: solid, text on solid, tinted background, readable text on that tint. */
function tone(name: string) {
  return {
    DEFAULT: paint(`prm-${name}`),
    foreground: paint(`prm-${name}-fg`),
    subtle: paint(`prm-${name}-subtle`),
    text: paint(`prm-${name}-text`),
  }
}

export default defineConfig({
  presets: [presetWind3()],
  // Scan the sources directly: classes in script constants (variant maps) are not seen by the build pipeline.
  content: { filesystem: ['app/**/*.{vue,ts,mjs}'] },
  theme: {
    colors: {
      background: paint('prm-bg'),
      foreground: paint('prm-fg'),
      card: paint('prm-bg-elevated'),
      border: paint('prm-border'),
      input: paint('input'),
      ring: paint('prm-border-focus'),
      muted: { DEFAULT: paint('prm-bg-muted'), foreground: paint('prm-fg-muted') },
      primary: tone('primary'),
      success: tone('success'),
      warning: tone('warning'),
      info: tone('info'),
      danger: tone('danger'),
    },
    borderRadius: {
      sm: 'var(--prm-radius-sm)',
      md: 'var(--prm-radius-md)',
      lg: 'var(--prm-radius-lg)',
    },
    boxShadow: {
      soft: 'var(--prm-shadow-soft)',
      strong: 'var(--prm-shadow-strong)',
    },
    fontFamily: {
      sans: 'var(--prm-font-sans)',
      mono: 'var(--prm-font-mono)',
    },
  },
})

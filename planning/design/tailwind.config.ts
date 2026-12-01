import type { Config } from "tailwindcss";

export default {
  content: ["./src/**/*.{ts,tsx,html}"],
  theme: {
    extend: {
      colors: {
        bg: "var(--color-bg)",
        surface: "var(--color-surface)",
        raised: "var(--color-surface-raised)",
        border: "var(--color-border)",
        "border-input": "var(--color-border-input)",
        text: "var(--color-text)",
        muted: "var(--color-text-muted)",
        accent: "var(--color-accent)",
        "on-accent": "var(--color-on-accent)",
        danger: "var(--color-danger)",
        success: "var(--color-success)",
        warning: "var(--color-warning)",
        "meter-low": "var(--color-meter-low)",
        "meter-mid": "var(--color-meter-mid)",
        "meter-high": "var(--color-meter-high)",
      },
      fontFamily: { sans: ["var(--font-sans)"], mono: ["var(--font-mono)"] },
      fontSize: {
        xs: ["10px", "12px"], sm: ["12px", "16px"], base: ["13px", "18px"], lg: ["16px", "22px"],
      },
      borderRadius: { sm: "3px", md: "6px", lg: "10px", pill: "999px" },
      spacing: { strip: "var(--strip-width)", bus: "var(--bus-width)", fader: "var(--fader-height)" },
      boxShadow: { knob: "var(--shadow-knob)", pop: "var(--shadow-pop)" },
      transitionDuration: { fast: "80ms", base: "150ms" },
    },
  },
} satisfies Config;

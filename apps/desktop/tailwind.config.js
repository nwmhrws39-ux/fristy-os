/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        ink: { 950: "#07050d", 900: "#0b0814", 850: "#110c1e", 800: "#171127", 700: "#221a37", 600: "#2e2448", 500: "#4a3f6b", 400: "#7d74a3", 300: "#a59fc0", 200: "#d4d0e6", 100: "#f5f3ff" },
        brand: { 400: "#a78bfa", 500: "#8b5cf6", 600: "#7c3aed", 700: "#6d28d9" },
      },
      fontFamily: { sans: ['"Segoe UI Variable"', '"Segoe UI"', "Inter", "system-ui", "sans-serif"] },
    },
  },
  plugins: [],
};

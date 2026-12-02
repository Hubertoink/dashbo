/** @type {import('tailwindcss').Config} */
module.exports = {
  content: ['./src/**/*.{html,js,svelte,ts}'],
  theme: {
    extend: {
      borderRadius: { dialog: 'var(--dialog-radius)', control: 'var(--dialog-control-radius)' }
    }
  },
  plugins: [require('@tailwindcss/forms')]
};

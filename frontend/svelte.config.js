import adapter from '@sveltejs/adapter-static';

/** @type {import('@sveltejs/kit').Config} */
const config = {
  kit: {
    adapter: adapter({
      fallback: process.env.DASHBO_DESKTOP === '1' ? 'index.html' : '200.html'
    })
  }
};

export default config;

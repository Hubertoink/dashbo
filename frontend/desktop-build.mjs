import { build } from 'vite';
process.env.DASHBO_DESKTOP = '1';
await build({ mode: 'desktop' });

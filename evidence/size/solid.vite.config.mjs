import solid from '@solidjs/vite-plugin'; export default {plugins:[solid()],build:{modulePreload:{polyfill:false},rollupOptions:{output:{entryFileNames:'app.js'}}}}

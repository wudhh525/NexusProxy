import {defineConfig} from "vite"; import vue from "@vitejs/plugin-vue";
export default defineConfig({plugins:[vue()],base:"./",build:{outDir:"bin/assets/www",target:"chrome79",emptyOutDir:true}})

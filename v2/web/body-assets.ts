// The checked body files, given to this page's build (v2/tools/import-body/body-assets.ts holds the check).
import type { Plugin } from 'vite';
import { bodyAssetFiles } from '../tools/import-body/body-assets.ts';

export function bodyAssets(root: string | undefined): Plugin {
  return {
    name: 'v2-body-assets',
    generateBundle() {
      if (!root) return; // Ordinary development can still name another explicit bodies URL.
      for (const file of bodyAssetFiles(root)) this.emitFile({ type: 'asset', fileName: 'assets/bodies/' + file.path, source: file.bytes });
    },
  };
}

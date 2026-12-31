// three.js is imported by its path in mars/viewer (a folder outside the workspace resolves no package): its types, for tsc.
declare module '*/three.module.js' { export * from 'three'; }
declare module '*/GLTFLoader.js' { export * from 'three/examples/jsm/loaders/GLTFLoader.js'; }
declare module '*/DRACOLoader.js' { export * from 'three/examples/jsm/loaders/DRACOLoader.js'; }
